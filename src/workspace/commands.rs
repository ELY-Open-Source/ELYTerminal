//! The Commands palette: every command of the keymap, found by its words, run where its keys would run it.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant, IconButton},
    i18n::text,
    navigation::{Command as Row, CommandPalette},
    primitives::IconName,
    theme::{ActiveTheme, ControlSize},
};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, FocusHandle, InteractiveElement,
    ParentElement, Pixels, SharedString, StatefulInteractiveElement, Styled, Window, WindowHandle,
    div,
};

use super::{
    CONTEXT, LastSession, SelectSession, Workspace,
    switch::Palette::{Commands, Sessions},
};
use crate::{
    keymap::{self, Command},
    settings::{SettingsStore, window::SettingsWindow},
    term::input::FIND_INPUT,
};

impl Workspace {
    /// The sessions column's keyboard button, which opens the palette.
    fn commands_button(&self, cx: &mut Context<Self>) -> IconButton {
        let this = cx.entity();
        IconButton::new("commands", IconName::Keyboard)
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            .tooltip(text(cx, "et.session.commands", &[]))
            .on_click(move |_, _, cx| this.update(cx, |this, cx| this.open_palette(Commands, cx)))
    }

    /// The sessions' rows over the Commands button and the pinned commands' buttons.
    pub(super) fn with_pinned(&self, list: AnyElement, cx: &mut Context<Self>) -> Div {
        let rows = div()
            .id("sessions")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_2()
            .child(list);
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(rows)
            // A line above the foot; its clip is its bounds.
            .child(
                div()
                    .flex_shrink_0()
                    .h(gpui::px(1.))
                    .bg(cx.theme().colors.border),
            )
            .child(self.foot(cx))
    }

    /// The Commands button, then a button for each pinned command, in the table's order, run in the shown session's focused pane.
    fn foot(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let pinned = &SettingsStore::get(cx).pinned;
        let this = cx.entity();
        let buttons: Vec<_> = keymap::commands()
            .into_iter()
            .filter(|command| pinned.contains(&command.name))
            .map(|command| {
                let this = this.clone();
                let id = SharedString::from(format!("pinned-{}", command.name));
                Button::new(id, command.title(cx))
                    .size(ControlSize::Sm)
                    .variant(ButtonVariant::Ghost)
                    .on_click(move |_, window, cx| {
                        let workspace = this.read(cx);
                        let Some(session) = workspace.sessions.get(workspace.active) else {
                            return log::warn!("app: {} has no session to run in", command.name);
                        };
                        let terminal = session.terminal().clone();
                        log::info!("app: {} from its pinned button", command.name);
                        let focus = gpui::Focusable::focus_handle(&terminal, cx);
                        run(&command, &focus, window, cx)
                    })
            })
            .collect();
        let snippets = self.snippet_buttons(1 + buttons.len(), cx);
        // At most half the column, scrolling, so the sessions' rows keep the rest.
        div()
            .id("pinned")
            .flex_shrink_0()
            .max_h(gpui::relative(0.5))
            .overflow_y_scroll()
            .track_scroll(&self.foot_scroll)
            .flex()
            .flex_wrap()
            .gap_1()
            .p_2()
            .child(self.commands_button(cx))
            .children(buttons)
            .children(snippets)
            .child(self.foot_ruler())
    }

    /// Notes the foot's scroll as each frame draws it.
    fn foot_ruler(&self) -> impl gpui::IntoElement {
        let (scroll, drawn) = (self.foot_scroll.clone(), self.foot_drawn.clone());
        let note = move |_, _, _: &mut Window, _: &mut App| {
            let now = scroll.offset();
            if drawn.replace(Some(now)) != Some(now) {
                log::debug!("app: the foot shows its scroll at {:?}", now.y);
            }
        };
        gpui::canvas(|_, _, _| (), note).absolute().size_0()
    }

    /// A button per snippet, the foot's children from `first` on.
    fn snippet_buttons(&self, first: usize, cx: &mut Context<Self>) -> Vec<Button> {
        let snippets = SettingsStore::get(cx).snippets.clone();
        let this = cx.entity();
        let button = |(index, snippet): (usize, crate::settings::Snippet)| {
            let this = this.clone();
            let scroll = self.foot_scroll.clone();
            let drawn = self.foot_drawn.clone();
            let id = gpui::ElementId::Name(format!("snippet {}", snippet.name).into());
            Button::new(id, snippet.name.clone())
                .size(ControlSize::Sm)
                .variant(ButtonVariant::Ghost)
                .on_click(move |event, window, cx| {
                    // A key runs only a snippet drawn whole.
                    if let ClickEvent::Keyboard(key) = event {
                        if drawn.get() != Some(scroll.offset()) {
                            window.refresh();
                            return log::info!(
                                "app: snippet {} waits for its scroll",
                                snippet.name
                            );
                        }
                        if !inside(scroll.bounds(), key.bounds, window.scale_factor()) {
                            scroll.scroll_to_item(first + index);
                            window.refresh();
                            return log::info!("app: snippet {} asks to scroll", snippet.name);
                        }
                    }
                    let workspace = this.read(cx);
                    let Some(session) = workspace.sessions.get(workspace.active) else {
                        return log::warn!(
                            "app: snippet {} has no session to type in",
                            snippet.name
                        );
                    };
                    let terminal = session.terminal().clone();
                    log::info!("app: snippet {} from its button", snippet.name);
                    let focus = gpui::Focusable::focus_handle(&terminal, cx);
                    window.focus(&focus, cx);
                    terminal.update(cx, |terminal, cx| terminal.typed(&snippet.text, cx));
                })
        };
        snippets.into_iter().enumerate().map(button).collect()
    }

    /// The window's content with the palette over it while open, outside the workspace's actions, so its keys stay the palette's; the switcher takes the sessions' own keys too.
    pub(super) fn with_commands(&self, root: Div, cx: &mut Context<Self>) -> Div {
        crate::interface::dress(div(), cx)
            .relative()
            .size_full()
            .on_action(
                cx.listener(|this, _: &super::switch::SwitchSession, _, cx| {
                    this.open_palette(Sessions, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &super::switch::OpenCommands, _, cx| {
                this.open_palette(Commands, cx)
            }))
            .on_action(cx.listener(|this, _: &LastSession, window, cx| {
                this.jump(this.sessions.len().saturating_sub(1), window, cx)
            }))
            .on_action(cx.listener(|this, select: &SelectSession, window, cx| {
                if select.0 < this.sessions.len() {
                    this.jump(select.0, window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .child(root)
            .children(
                self.commands_palette(cx)
                    .map(|palette| self.palette.hold(Commands, palette)),
            )
            .children(
                self.switcher(cx)
                    .map(|switcher| self.palette.hold(Sessions, switcher).key_context(CONTEXT)),
            )
    }

    /// The palette while open: each command a press can run now, in its group with its keys.
    fn commands_palette(&self, cx: &mut Context<Self>) -> Option<CommandPalette> {
        if self.palette.open != Some(super::switch::Palette::Commands) {
            return None;
        }
        let terminal = self.sessions.get(self.active)?.terminal().clone();
        let finding = terminal.read(cx).find_focus(cx);
        let settings = settings_window(cx);
        let shortcuts = &SettingsStore::get(cx).shortcuts;
        let all = keymap::commands();
        let (closer, this) = (cx.entity(), cx.entity());
        let mut palette = CommandPalette::new("commands", move |_, cx| {
            closer.update(cx, |this, cx| {
                this.close_palette(super::switch::Palette::Commands, cx)
            })
        });
        for group in all.chunk_by(|a, b| a.group == b.group) {
            let rows = group
                .iter()
                // Its own opener cannot run while it is open.
                .filter(|command| command.name != "open_commands")
                .filter(|command| place(command, finding.is_some(), settings.is_some()).is_some())
                .map(|command| {
                    let keys = command.keys(shortcuts, &all);
                    let row = Row::new(command.name.clone(), command.title(cx));
                    keys.into_iter().fold(row, Row::keys)
                });
            palette = palette.group(text(cx, group[0].group, &[]), rows);
        }
        Some(palette.on_run(move |name, window, cx| {
            let Some(command) = keymap::commands().into_iter().find(|c| c.name == **name) else {
                log::error!("app: the Commands palette ran {name}, which no command is");
                return;
            };
            let workspace = this.read(cx);
            let Some(terminal) = workspace.sessions.get(workspace.active) else {
                return;
            };
            let terminal = terminal.terminal().clone();
            let finding = terminal.read(cx).find_focus(cx);
            let settings = settings_window(cx);
            log::info!("app: {name} from the Commands palette");
            match place(&command, finding.is_some(), settings.is_some()) {
                Some(Place::Terminal) => {
                    let focus = gpui::Focusable::focus_handle(&terminal, cx);
                    run(&command, &focus, window, cx)
                }
                Some(Place::Find) => run(
                    &command,
                    &finding.expect("the find box is open"),
                    window,
                    cx,
                ),
                Some(Place::Settings) => {
                    let settings = settings.expect("Settings is open");
                    let ran = settings.update(cx, |_, window, cx| {
                        window.dispatch_action(command.action(), cx)
                    });
                    if let Err(error) = ran {
                        log::error!("app: {name} did not reach Settings: {error:#}");
                    }
                }
                None => log::warn!("app: {name} has nowhere to run now"),
            }
        }))
    }
}

/// Where a command runs.
enum Place {
    Terminal,
    Find,
    Settings,
}

/// Where a command runs now: the find box's own while it is open, Settings' own while that is, the rest in the shown terminal.
fn place(command: &Command, finding: bool, settings: bool) -> Option<Place> {
    match command.context() {
        Some(FIND_INPUT) => finding.then_some(Place::Find),
        Some(context) if context == crate::settings::window::CONTEXT => {
            settings.then_some(Place::Settings)
        }
        _ => Some(Place::Terminal),
    }
}

/// Hands `focus` the keys, then runs the command there, as its key would.
fn run(command: &Command, focus: &FocusHandle, window: &mut Window, cx: &mut App) {
    window.focus(focus, cx);
    window.dispatch_action(command.action(), cx);
}

/// The open Settings window.
fn settings_window(cx: &App) -> Option<WindowHandle<SettingsWindow>> {
    cx.windows()
        .into_iter()
        .find_map(|window| window.downcast::<SettingsWindow>())
}

/// Whether `item` lies within `view`, edges in device pixels.
fn inside(view: Bounds<Pixels>, item: Bounds<Pixels>, scale: f32) -> bool {
    let edges = |bounds: Bounds<Pixels>| {
        let device = |at: Pixels| (f32::from(at) * scale).round() as i32;
        let (start, end) = (bounds.origin, bounds.bottom_right());
        (
            device(start.x),
            device(start.y),
            device(end.x),
            device(end.y),
        )
    };
    let ((left, top, right, bottom), (x, y, far_x, far_y)) = (edges(view), edges(item));
    left <= x && top <= y && far_x <= right && far_y <= bottom
}

#[cfg(test)]
mod tests {
    use gpui::{point, px, size};

    use super::*;

    #[test]
    fn a_button_whole_at_125_percent_is_inside() {
        let at = |x: f32, width: f32| {
            Bounds::new(point(px(x / 1.25), px(0.)), size(px(width / 1.25), px(20.)))
        };
        let view = at(0., 400.);
        assert!(
            inside(view, at(10., 71.), 1.25),
            "whole, 10 and 71 device pixels"
        );
        assert!(!inside(view, at(380., 71.), 1.25), "cut at the right");
    }

    #[test]
    fn each_command_runs_where_its_keys_would_and_only_there() {
        let commands = keymap::commands();
        let at = |name: &str, finding, settings| {
            let command = commands.iter().find(|c| c.name == name).expect(name);
            place(command, finding, settings).map(|place| matches!(place, Place::Terminal))
        };
        for name in [
            "new_session",
            "session_8",
            "last_session",
            "copy",
            "next_prompt",
            "quit",
        ] {
            assert_eq!(at(name, false, false), Some(true), "{name}");
        }
        assert_eq!(at("find_newer", false, true), None, "no find box open");
        assert_eq!(at("find_newer", true, false), Some(false));
        assert_eq!(at("close_settings", true, false), None, "no Settings open");
        assert_eq!(at("close_settings", false, true), Some(false));
    }
}
