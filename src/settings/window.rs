use std::{fmt::Debug, path::PathBuf};

use ely_gpui_component::{
    buttons::SegmentedControl,
    feedback::InlineMessage,
    forms::{InputEvent, Switch, TextInput},
    i18n::{I18n, text},
    layout::Collapsible,
    lists::{ListItem, SelectableList},
    primitives::{Disclosure, FocusRing, FocusScope, Icon, IconName, Severity},
    shell::{ColumnShell, ResizeBorder, ShellColumn},
    theme::{ActiveTheme, ControlSize, IconSize, Radius},
};
use gpui::{
    App, AppContext, Bounds, Context, Div, Entity, FocusHandle, FontWeight, Global,
    InteractiveElement, IntoElement, ParentElement, Render, ScrollAnchor, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Task, TitlebarOptions, Window,
    WindowBounds, WindowDecorations, WindowOptions, actions, div, prelude::FluentBuilder, px, size,
};

use super::{Settings, SettingsStore, StartIn};
use crate::{app::APP_ID, menus, term::BLINK, updates::Updates};

mod appearance;
#[cfg(windows)]
mod defterm;
#[cfg(windows)]
mod explorer;
mod general;
mod picture;
mod shortcuts;

actions!(elyterminal, [OpenSettings, CloseSettings]);

/// The key context of the settings window's content.
pub const CONTEXT: &str = "Settings";

/// Each category's key, its name's key and its icon.
const SECTIONS: [(&str, &str, IconName); 3] = [
    ("general", "et.settings.general", IconName::Settings),
    ("appearance", "et.settings.appearance", IconName::Palette),
    ("shortcuts", "et.terminal.shortcuts", IconName::Keyboard),
];

/// Answers Open Settings from any window.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenSettings, cx| open_window(cx));
}

/// A settings window asked of gpui and not yet open, which gpui does not list.
struct Opening(bool);

impl Global for Opening {}

/// What an Open Settings does.
#[derive(Debug, PartialEq)]
enum Step {
    Forward,
    Wait,
    Open,
}

/// The step for a settings window `open`, or `opening` and not yet listed.
fn step(open: bool, opening: bool) -> Step {
    match (open, opening) {
        (true, _) => Step::Forward,
        (false, true) => Step::Wait,
        (false, false) => Step::Open,
    }
}

/// Opens the settings window, or brings the open one forward.
fn open_window(cx: &mut App) {
    let open = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<SettingsWindow>());
    let opening = cx.try_global::<Opening>().is_some_and(|opening| opening.0);
    match (step(open.is_some(), opening), open) {
        (Step::Forward, Some(window)) => {
            log::info!("settings: the window comes forward");
            let forward = window.update(cx, |_, window, _| window.activate_window());
            if let Err(error) = forward {
                log::error!("settings: the window did not come forward: {error:#}");
            }
            return;
        }
        (Step::Wait, _) => return log::info!("settings: the window is already opening"),
        _ => {}
    }
    let bounds = Bounds::centered(None, size(px(900.0), px(640.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(text(cx, "et.settings.title", &[])),
            appears_transparent: true,
            traffic_light_position: Some(cx.theme().traffic_light_origin()),
        }),
        // Ely's column draws the controls; only Linux reads this.
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };
    cx.set_global(Opening(true));
    let opening = cx.open_window(options, |window, cx| {
        window.set_app_id(APP_ID);
        cx.new(|cx| SettingsWindow::new(window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = opening.await;
        cx.update(|cx| cx.set_global(Opening(false)));
        match opened {
            Ok(_) => log::info!("settings: the window opens"),
            Err(error) => log::error!("settings: the window did not open: {error:#}"),
        }
    })
    .detach();
}

/// The settings window: categories in one column, the open one's rows in the next, each scrolling on its own.
pub struct SettingsWindow {
    focus: FocusHandle,
    section: SharedString,
    /// The open page's Advanced rows show; shut as the window opens and at each page.
    advanced: bool,
    /// Start in was set to Folder with no folder saved; the row shows until one is.
    folder_waits: bool,
    /// The page's scroll, and the custom theme editor's top in it.
    page: ScrollHandle,
    pub(super) editor_top: ScrollAnchor,
    /// New theme made a theme; the next frame scrolls its editor to the top.
    pub(super) reveal: bool,
    shell: Entity<TextInput>,
    /// Start in's own folder, typed or browsed.
    folder: Entity<TextInput>,
    /// The shortcut list's search, and the command whose key is being recorded.
    search: Entity<TextInput>,
    recording: Option<shortcuts::Recording>,
    /// The command whose recorded key the settings refused, and why.
    key_refused: Option<(String, SharedString)>,
    /// Why the typed shell and folder are not saved.
    refused: Option<SharedString>,
    refused_folder: Option<SharedString>,
    /// The background picture's fields: its file, scope, size, position and repeat.
    picture: picture::Fields,
    /// Why the last change did not save.
    failed: Option<SharedString>,
    /// Refusals so far; a field keyed by it drops its draft and shows the settings again.
    drafts: usize,
    font: Entity<TextInput>,
    cjk_font: Entity<TextInput>,
    interface_font: Entity<TextInput>,
    /// A picker's input for each fallback family, and one for the family being added.
    fallbacks: Vec<Entity<TextInput>>,
    /// The empty picker that adds a fallback shows.
    adding: bool,
    profiles: Vec<general::profiles::Fields>,
    snippets: Vec<general::snippets::Fields>,
    /// Whether the cursor preview shows, as it blinks.
    lit: bool,
    /// The worn custom theme the editor shows, its name and its chosen color.
    editing: Option<String>,
    theme_name: Entity<TextInput>,
    _named: Subscription,
    slot: usize,
    /// The custom theme whose deletion is being asked about.
    deleting: Option<String>,
    _typed: [Subscription; 2],
    _settings: Subscription,
    _updates: Subscription,
    _language: Subscription,
    _blink: Task<()>,
}

impl SettingsWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shell = cx.new(|cx| {
            let placeholder = text(cx, "et.settings.login_shell", &[]);
            let mut input = TextInput::new(window, cx).placeholder(placeholder);
            input.set_text(SettingsStore::get(cx).shell.clone(), cx);
            input
        });
        let folder = cx.new(|cx| {
            let mut input = TextInput::new(window, cx);
            input.set_text(SettingsStore::get(cx).start_folder.clone(), cx);
            input
        });
        let font = cx.new(|cx| TextInput::new(window, cx));
        let cjk_font = cx.new(|cx| TextInput::new(window, cx));
        let interface_font = cx.new(|cx| TextInput::new(window, cx));
        let (theme_name, named) = Self::name_field(None, String::new(), window, cx);
        let search = cx.new(|cx| {
            let placeholder = text(cx, "et.settings.search_shortcuts", &[]);
            TextInput::new(window, cx).placeholder(placeholder)
        });
        let typed = [
            cx.subscribe(&shell, |this, input, event: &InputEvent, cx| {
                if let InputEvent::Changed = event {
                    let shell = input.read(cx).text().to_string();
                    let put = |settings: &mut Settings, shell| settings.shell = shell;
                    this.refused = this.save_typed("shell", shell, put, cx);
                }
            }),
            cx.subscribe(&folder, |this, input, event: &InputEvent, cx| {
                if let InputEvent::Changed = event {
                    let folder = input.read(cx).text().to_string();
                    let waits = this.folder_waits;
                    let put = move |settings: &mut Settings, folder: String| {
                        if waits && !folder.is_empty() {
                            settings.start_in = StartIn::Folder;
                        }
                        settings.start_folder = folder;
                    };
                    this.refused_folder = this.save_typed("start_folder", folder, put, cx);
                    this.folder_waits &= this.refused_folder.is_some();
                }
            }),
        ];
        let picture = picture::Fields::new(window, cx);
        let profiles = general::profiles::fields(window, cx);
        let snippets = general::snippets::fields(window, cx);
        let page = ScrollHandle::new();
        // Focus inside, so the window's keys find its context.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            focus,
            section: SECTIONS[0].0.into(),
            advanced: false,
            folder_waits: false,
            editor_top: ScrollAnchor::for_handle(page.clone()),
            page,
            reveal: false,
            shell,
            folder,
            search,
            recording: None,
            key_refused: None,
            refused: None,
            refused_folder: None,
            picture,
            failed: None,
            drafts: 0,
            font,
            cjk_font,
            interface_font,
            fallbacks: Vec::new(),
            adding: false,
            profiles,
            snippets,
            lit: true,
            editing: None,
            theme_name,
            _named: named,
            slot: 0,
            deleting: None,
            _typed: typed,
            _settings: cx.observe_global::<SettingsStore>(|_, cx| cx.notify()),
            _updates: cx.observe_global::<Updates>(|_, cx| cx.notify()),
            _language: cx.observe_global_in::<I18n>(window, Self::speak),
            _blink: Self::blink(cx),
        }
    }

    /// Rewords its title and fields in the chosen language.
    fn speak(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.set_window_title(&text(cx, "et.settings.title", &[]));
        let (shell, search) = (self.shell.clone(), self.search.clone());
        shell.update(cx, |input, cx| {
            input.set_placeholder(text(cx, "et.settings.login_shell", &[]), cx)
        });
        search.update(cx, |input, cx| {
            input.set_placeholder(text(cx, "et.settings.search_shortcuts", &[]), cx)
        });
        self.profiles = general::profiles::fields(window, cx);
    }

    /// Blinks the cursor preview as a terminal blinks its cursor, while it shows.
    fn blink(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BLINK).await;
                let ticked = this.update(cx, |this, cx| {
                    if this.section == "appearance" && SettingsStore::get(cx).cursor_blink {
                        this.lit = !this.lit;
                        cx.notify();
                    }
                });
                if ticked.is_err() {
                    break;
                }
            }
        })
    }

    /// Saves Browse's pick as typed; refuses one not in UTF-8 or holding a line break.
    pub(super) fn chosen(&mut self, field: &'static str, path: PathBuf, cx: &mut Context<Self>) {
        let (input, refused) = match field {
            "shell" => (self.shell.clone(), &mut self.refused),
            "start_folder" => (self.folder.clone(), &mut self.refused_folder),
            "background_image" => (self.picture.image.clone(), &mut self.picture.refused_image),
            other => unreachable!("settings: no path field {other}"),
        };
        let Some(text) = path.to_str() else {
            let why = format!(
                "{field} is {}, not in UTF-8, which the settings cannot hold",
                path.display()
            );
            log::error!("settings: {why}");
            *refused = Some(why.into());
            return cx.notify();
        };
        if let Err(why) = crate::settings::one_line(field, text) {
            log::error!("settings: {why}");
            *refused = Some(why.to_string().into());
            return cx.notify();
        }
        input.update(cx, |input, cx| input.set_text(text, cx));
    }

    /// Saves a field through `put`, or returns the store's reason.
    fn save_typed(
        &mut self,
        field: &str,
        value: String,
        put: impl FnOnce(&mut Settings, String),
        cx: &mut Context<Self>,
    ) -> Option<SharedString> {
        let saved = SettingsStore::update(cx, |settings| put(settings, value.clone()));
        cx.notify();
        match saved {
            Ok(()) => {
                log::info!("settings: {field} is {value:?}");
                self.failed = None;
                None
            }
            Err(error) => {
                log::debug!("settings: {field} stays: {error:#}");
                Some(format!("{error:#}").into())
            }
        }
    }
}

impl SettingsWindow {
    /// Advanced under its chevron, then `rows`, shown while it is open.
    fn fold(&self, rows: impl IntoElement, cx: &Context<Self>) -> Div {
        let this = cx.entity();
        let open = self.advanced;
        let header = div()
            .id("settings-advanced")
            .flex()
            .items_center()
            .gap_2()
            .px_1()
            .border_1()
            .border_color(gpui::transparent_black())
            .rounded(cx.theme().radius(Radius::Md))
            .tab_index(0)
            .focus_ring(cx)
            .cursor_pointer()
            .font_weight(FontWeight::SEMIBOLD)
            .on_click(move |_, _, cx| {
                this.update(cx, |this, cx| {
                    this.advanced = !this.advanced;
                    log::info!("settings: advanced {}", this.advanced);
                    cx.notify();
                })
            })
            .child(Disclosure::new("settings-advanced-chevron", open).size(IconSize::Sm))
            .child(text(cx, "et.settings.advanced", &[]));
        div().flex().flex_col().gap_4().child(header).child(
            Collapsible::new(
                SharedString::from(format!("settings-advanced-{}", self.section)),
                open,
            )
            .child(rows),
        )
    }
}

/// The categories; a press, Up and Down, or Enter opens one.
fn sections(open: &SharedString, cx: &Context<SettingsWindow>) -> SelectableList {
    let muted = cx.theme().colors.fg_muted;
    let list = SECTIONS.iter().fold(
        SelectableList::new("settings-section-list").selected([open.clone()]),
        |list, (key, name, icon)| {
            let name = text(cx, name, &[]);
            let item = ListItem::new(SharedString::from(format!("settings-section-{key}")), name)
                .leading(Icon::new(*icon).size(IconSize::Sm).color(muted));
            list.row(*key, item)
        },
    );
    let show = {
        let this = cx.entity();
        move |key: &SharedString, cx: &mut App| {
            log::info!("settings: open {key}");
            this.update(cx, |this, cx| {
                this.section = key.clone();
                this.advanced = false;
                this.folder_waits = false;
                cx.notify();
            });
        }
    };
    let enter = show.clone();
    list.on_change(move |keys, _, cx| {
        if let Some(key) = keys.first() {
            show(key, cx);
        }
    })
    .on_activate(move |key, _, cx| enter(key, cx))
}

/// A switch that saves through `put`.
fn switch(
    this: &Entity<SettingsWindow>,
    field: &'static str,
    on: bool,
    put: fn(&mut Settings, bool),
) -> Switch {
    let this = this.clone();
    Switch::new(field, on).on_change(move |on, _, cx| {
        set(&this, format!("{field} is {on}"), cx, |settings| {
            put(settings, on)
        });
    })
}

/// Segments for `choices` that save the chosen value through `put`.
fn choice<T: Copy + PartialEq + Debug + 'static>(
    this: &Entity<SettingsWindow>,
    field: &'static str,
    choices: &'static [(T, &'static str, &'static str)],
    now: T,
    put: fn(&mut Settings, T),
    cx: &App,
) -> SegmentedControl {
    let (_, key, _) = choices
        .iter()
        .find(|(each, ..)| *each == now)
        .expect("every choice is offered");
    let this = this.clone();
    choices
        .iter()
        .fold(
            SegmentedControl::new(field, *key),
            |control, (_, key, name)| control.segment(*key, text(cx, name, &[]), None),
        )
        .size(ControlSize::Sm)
        .on_change(move |key, _, cx| {
            let (value, ..) = choices
                .iter()
                .find(|(_, each, _)| *each == key.as_ref())
                .expect("a choice the control offers");
            let value = *value;
            set(&this, format!("{field} is {value:?}"), cx, |settings| {
                put(settings, value)
            });
        })
}

/// Saves one change and logs it, telling whether the settings hold it; a refused one changes nothing, and the window says why.
fn set(
    this: &Entity<SettingsWindow>,
    change: String,
    cx: &mut App,
    edit: impl FnOnce(&mut Settings),
) -> bool {
    let mut next = SettingsStore::get(cx).clone();
    edit(&mut next);
    if next == *SettingsStore::get(cx) {
        return true;
    }
    let failed = match SettingsStore::update(cx, |settings| *settings = next) {
        Ok(()) => {
            log::info!("settings: {change}");
            None
        }
        Err(error) => {
            log::error!("settings: refused {change}: {error:#}");
            Some(format!("{error:#}").into())
        }
    };
    let saved = failed.is_none();
    this.update(cx, |this, cx| {
        this.drafts += usize::from(!saved);
        this.failed = failed;
        cx.notify();
    });
    saved
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match self.section.as_ref() {
            "appearance" => {
                self.grow_fallbacks(window, cx);
                self.follow_custom(window, cx);
                self.appearance(window, cx).into_any_element()
            }
            "general" => self.general(cx).into_any_element(),
            "shortcuts" => self.shortcuts(cx).into_any_element(),
            other => unreachable!("settings: no section {other}"),
        };
        let page = div()
            .flex()
            .flex_col()
            .gap_4()
            .children((self.failed.clone()).map(|why| InlineMessage::new(Severity::Danger, why)))
            .child(page);
        let (_, name, _) = SECTIONS
            .iter()
            .find(|(key, ..)| *key == self.section.as_ref())
            .expect("the open section is listed");
        let list = div()
            .id("settings-list")
            .size_full()
            .overflow_y_scroll()
            .p_2()
            .child(sections(&self.section, cx));
        // Laid out with the new editor in this frame; the scroll lands after it.
        if std::mem::take(&mut self.reveal) {
            log::info!("settings: the new theme's editor scrolls into view");
            self.editor_top.scroll_to(window, cx);
            window.request_animation_frame();
        }
        let body = div()
            .id("settings-body")
            .size_full()
            .track_scroll(&self.page)
            .overflow_y_scroll()
            .p_6()
            .child(page);
        // The categories and the page scroll apart.
        let shell = ColumnShell::new("settings")
            .column(
                ShellColumn::new("settings-sections")
                    .width(cx.theme().label_width() * 1.25)
                    .title(text(cx, "et.settings.title", &[]))
                    .child(list),
            )
            .column(
                ShellColumn::new("settings-page")
                    .title(text(cx, name, &[]))
                    .child(body),
            );
        // The context sits above the focus root, so its keys work wherever focus is.
        crate::interface::dress(div(), cx)
            .size_full()
            .key_context(CONTEXT)
            .map(menus::window_actions)
            .on_action(|_: &CloseSettings, window, _| {
                log::info!("settings: the window closes");
                window.remove_window();
            })
            .on_action(|_: &OpenSettings, window, _| {
                log::info!("settings: the window comes forward");
                window.activate_window();
            })
            .children(self.delete_dialog(cx))
            .child(
                ResizeBorder::new()
                    .child(FocusScope::new(&self.focus).root().size_full().child(shell)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_open_settings_while_the_first_opens_opens_none() {
        assert_eq!(step(false, false), Step::Open);
        assert_eq!(step(false, true), Step::Wait);
        assert_eq!(step(true, false), Step::Forward);
        assert_eq!(step(true, true), Step::Forward);
    }
}
