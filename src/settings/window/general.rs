use std::path::PathBuf;

use ely_gpui_component::{
    buttons::{Button, SegmentedControl},
    feedback::InlineMessage,
    forms::{NumberInput, PathInput, Switch},
    i18n::text,
    primitives::Severity,
    settings::{SettingsRow, SettingsSection},
    theme::{ActiveTheme, ControlSize},
};
use gpui::{
    App, Context, Div, Entity, ParentElement, SharedString, Styled, Window, div,
    prelude::FluentBuilder,
};

use super::{SettingsWindow, choice, set, switch};
use crate::{
    settings::{Language, OptionAsAlt, SCROLLBACK, SettingsStore, StartIn},
    updates::{self, Updates, VERSION},
};

pub(super) mod profiles;
pub(super) mod snippets;

/// Each language, its key, and its own name's key.
const LANGUAGES: [(Language, &str, &str); 2] = [
    (Language::English, "en-US", "et.language.english"),
    (Language::SimplifiedChinese, "zh-CN", "et.language.chinese"),
];

/// Each way Option types Alt, its key and name's key.
const OPTIONS: [(OptionAsAlt, &str, &str); 4] = [
    (OptionAsAlt::Off, "off", "et.option.off"),
    (OptionAsAlt::Left, "left", "et.option.left"),
    (OptionAsAlt::Right, "right", "et.option.right"),
    (OptionAsAlt::Both, "both", "et.option.both"),
];

impl SettingsWindow {
    /// Language, where sessions start, updates and Ely; the terminal's own rows, profiles and snippets under Advanced.
    pub(super) fn general(&self, cx: &Context<Self>) -> Div {
        let settings = SettingsStore::get(cx);
        let this = cx.entity();
        let word = |key: &str| text(cx, key, &[]);
        let shell = PathInput::new("settings-shell", &self.shell).on_choose(chosen(&this, "shell"));
        let shell = path_field(shell, self.refused.clone(), cx);
        let folder = PathInput::new("settings-start-folder", &self.folder)
            .directories()
            .on_choose(chosen(&this, "start_folder"));
        let folder = path_field(folder, self.refused_folder.clone(), cx);
        let start = match settings.start_in {
            _ if self.folder_waits => "folder",
            StartIn::Home => "home",
            StartIn::Session => "session",
            StartIn::Folder => "folder",
        };
        // A saved folder keeps its row, so it can be cleared under Home or Session too.
        let folder_row = start == "folder" || !settings.start_folder.is_empty();
        let start = SegmentedControl::new("settings-start-in", start)
            .segment("home", word("et.start.home"), None)
            .segment("session", word("et.start.session"), None)
            .segment("folder", word("et.start.folder"), None)
            .size(ControlSize::Sm)
            .on_change({
                let this = this.clone();
                move |value, _, cx| start_in(&this, value, cx)
            });
        let lines = NumberInput::new(("scrollback", self.drafts), f64::from(settings.scrollback))
            .range(f64::from(*SCROLLBACK.start()), f64::from(*SCROLLBACK.end()))
            .step(1000.)
            .size(ControlSize::Sm)
            .on_commit({
                let this = this.clone();
                move |lines, _, cx| {
                    let lines = lines as u32;
                    set(&this, format!("scrollback is {lines}"), cx, |settings| {
                        settings.scrollback = lines
                    });
                }
            });
        let language = choice(
            &this,
            "language",
            &LANGUAGES,
            settings.language,
            |settings, language| settings.language = language,
            cx,
        );
        let restore = switch(
            &this,
            "restore_sessions",
            settings.restore_sessions,
            |settings, on| settings.restore_sessions = on,
        );
        let ely = switch(&this, "ely", settings.ely, |settings, on| settings.ely = on);
        let general = SettingsSection::new(word("et.settings.general"))
            .row(SettingsRow::new(word("et.appearance.language")).control(language))
            .row(SettingsRow::new(word("et.terminal.shell")).control(shell))
            .row(SettingsRow::new(word("et.terminal.start_in")).control(start))
            .when(folder_row, |general| {
                general.row(
                    SettingsRow::new(word("et.terminal.start_folder"))
                        .description(word("et.terminal.start_folder_hint"))
                        .control(folder),
                )
            })
            .row(
                SettingsRow::new(word("et.terminal.restore"))
                    .description(word("et.terminal.restore_hint"))
                    .control(restore),
            )
            .row(
                SettingsRow::new(word("et.terminal.ely"))
                    .description(word("et.terminal.ely_hint"))
                    .control(ely),
            )
            .row(
                SettingsRow::new(word("et.terminal.auto_updates"))
                    .description(word("et.terminal.auto_updates_hint"))
                    .control(auto_check(&this, settings.check_updates)),
            )
            .row(updates_row(cx));
        #[cfg(windows)]
        let general = general
            .row(super::explorer::row(&cx.entity(), cx))
            .row(super::defterm::row(&cx.entity(), cx));
        let mut section = SettingsSection::new(word("et.settings.terminal"))
            .row(SettingsRow::new(word("et.terminal.scrollback")).control(lines));
        // Off macOS, Alt is always Alt.
        if cfg!(target_os = "macos") {
            let option = choice(
                &this,
                "option_as_alt",
                &OPTIONS,
                settings.option_as_alt,
                |settings, option| settings.option_as_alt = option,
                cx,
            );
            let natural = switch(
                &this,
                "natural_text_editing",
                settings.natural_text_editing,
                |settings, on| settings.natural_text_editing = on,
            );
            section = section
                .row(SettingsRow::new(word("et.terminal.option_as_alt")).control(option))
                .row(
                    SettingsRow::new(word("et.terminal.natural"))
                        .description(word("et.terminal.natural_hint"))
                        .control(natural),
                );
        }
        let copy = switch(
            &this,
            "copy_on_select",
            settings.copy_on_select,
            |settings, on| settings.copy_on_select = on,
        );
        let right = switch(
            &this,
            "right_click_paste",
            settings.right_click_paste,
            |settings, on| settings.right_click_paste = on,
        );
        let guard = switch(
            &this,
            "paste_protection",
            settings.paste_protection,
            |settings, on| settings.paste_protection = on,
        );
        let quit = switch(
            &this,
            "confirm_quit",
            settings.confirm_quit,
            |settings, on| settings.confirm_quit = on,
        );
        let low = switch(&this, "ely_low", settings.ely_low, |settings, on| {
            settings.ely_low = on
        });
        let middle = switch(
            &this,
            "middle_close",
            settings.middle_close,
            |settings, on| settings.middle_close = on,
        );
        let strip = switch(
            &this,
            "session_strip",
            settings.session_strip,
            |settings, on| settings.session_strip = on,
        );
        let section = section
            .row(SettingsRow::new(word("et.terminal.copy_on_select")).control(copy))
            .row(
                SettingsRow::new(word("et.terminal.right_click_paste"))
                    .description(word("et.terminal.right_click_paste_hint"))
                    .control(right),
            )
            .row(
                SettingsRow::new(word("et.terminal.paste_protection"))
                    .description(word("et.terminal.paste_protection_hint"))
                    .control(guard),
            )
            .row(
                SettingsRow::new(word("et.terminal.confirm_quit"))
                    .description(word("et.terminal.confirm_quit_hint"))
                    .control(quit),
            )
            .row(
                SettingsRow::new(word("et.terminal.middle_close"))
                    .description(word("et.terminal.middle_close_hint"))
                    .control(middle),
            )
            .row(
                SettingsRow::new(word("et.terminal.session_strip"))
                    .description(word("et.terminal.session_strip_hint"))
                    .control(strip),
            )
            .row(
                SettingsRow::new(word("et.terminal.ely_low"))
                    .description(word("et.terminal.ely_low_hint"))
                    .control(low),
            )
            .row(
                SettingsRow::new(word("et.terminal.control"))
                    .description(word("et.terminal.control_hint"))
                    .control(switch(
                        &this,
                        "control",
                        settings.control,
                        |settings, on| settings.control = on,
                    )),
            );
        let advanced = div()
            .flex()
            .flex_col()
            .gap_6()
            .child(section)
            .child(self.profiles_section(cx))
            .child(self.snippets_section(cx));
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(general)
            .child(self.fold(advanced, cx))
    }
}

/// The switch for automatic checks; turning it on checks at once.
fn auto_check(this: &Entity<SettingsWindow>, on: bool) -> Switch {
    let this = this.clone();
    Switch::new("check_updates", on).on_change(move |on, _, cx| {
        let change = format!("check_updates is {on}");
        if set(&this, change, cx, |settings| settings.check_updates = on) && on {
            updates::check(false, cx);
        }
    })
}

/// What the last check found, in the words the Updates row shows.
fn status(found: &Updates, cx: &App) -> SharedString {
    match found {
        Updates::Unchecked => text(cx, "et.updates.unchecked", &[("version", VERSION)]),
        Updates::Checking => text(cx, "et.updates.checking", &[("version", VERSION)]),
        Updates::Latest => text(cx, "et.updates.latest", &[("version", VERSION)]),
        Updates::Newer { version, .. } => text(
            cx,
            "et.updates.newer",
            &[("version", version), ("current", VERSION)],
        ),
        Updates::Fetching(version) => text(cx, "et.updates.fetching", &[("version", version)]),
        Updates::Ready(version) => text(cx, "et.updates.ready", &[("version", version)]),
        Updates::Failed(why) => text(
            cx,
            "et.updates.failed",
            &[("version", VERSION), ("why", why)],
        ),
    }
}

/// What the last check found, a button that checks now, one that installs a newer release, and one that restarts into it.
fn updates_row(cx: &App) -> SettingsRow {
    let found = cx.global::<Updates>();
    let check = Button::new("check-updates", text(cx, "et.updates.check", &[]))
        .size(ControlSize::Sm)
        .loading(*found == Updates::Checking)
        .on_click(|_, _, cx| updates::check(false, cx));
    let open = match found {
        Updates::Newer { .. } | Updates::Fetching(_) => Some(
            Button::new("install-update", text(cx, "et.updates.update", &[]))
                .primary()
                .size(ControlSize::Sm)
                .loading(matches!(found, Updates::Fetching(_)))
                .on_click(|_, _, cx| updates::update(cx)),
        ),
        Updates::Ready(_) => Some(
            Button::new("restart-update", text(cx, "et.updates.restart", &[]))
                .primary()
                .size(ControlSize::Sm)
                .on_click(|_, _, cx| crate::menus::leave(crate::workspace::Leave::Restart, cx)),
        ),
        _ => None,
    };
    let control = div()
        .flex()
        .items_center()
        .gap_2()
        .children(open)
        .child(check);
    SettingsRow::new(text(cx, "et.updates.title", &[]))
        .description(status(found, cx))
        .control(control)
}

/// Hands Browse's pick for `field` to the window.
pub(super) fn chosen(
    this: &Entity<SettingsWindow>,
    field: &'static str,
) -> impl Fn(PathBuf, &mut Window, &mut App) + 'static {
    let this = this.clone();
    move |path, _, cx| this.update(cx, |this, cx| this.chosen(field, path, cx))
}

/// A path field, with why its text is not saved.
pub(super) fn path_field(path: PathInput, refused: Option<SharedString>, cx: &App) -> Div {
    let refused = refused.map(|why| InlineMessage::new(Severity::Danger, why));
    let field = div().w(cx.theme().prose_width()).flex().flex_col().gap_1();
    field.child(path).children(refused)
}

/// Where new sessions start, as the settings keep it.
fn start_in(this: &Entity<SettingsWindow>, value: &SharedString, cx: &mut App) {
    let start = match value.as_ref() {
        "home" => StartIn::Home,
        "session" => StartIn::Session,
        "folder" => StartIn::Folder,
        other => unreachable!("settings: no start {other}"),
    };
    // Folder with none saved waits for one: its row shows, and the folder saved sets Start in.
    let waiting = start == StartIn::Folder && SettingsStore::get(cx).start_folder.is_empty();
    this.update(cx, |this, cx| {
        this.folder_waits = waiting;
        cx.notify();
    });
    if waiting {
        log::info!("settings: Start in waits for a folder");
        return;
    }
    set(
        this,
        format!("new sessions start in {start:?}"),
        cx,
        |settings| settings.start_in = start,
    );
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::i18n::catalogs;

    #[gpui::test]
    fn the_updates_row_names_the_running_version_with_no_network(cx: &mut TestAppContext) {
        for language in [Language::English, Language::SimplifiedChinese] {
            cx.update(|cx| {
                cx.set_global(catalogs(language));
                let why = "updates: curl failed: curl: (6) Could not resolve host".to_string();
                let failed = status(&Updates::Failed(why.clone()), cx);
                assert!(failed.contains(&why), "{failed}");
                for shown in [status(&Updates::Checking, cx), failed] {
                    assert!(shown.contains(VERSION), "{language:?}: {shown}");
                }
            });
        }
    }
}
