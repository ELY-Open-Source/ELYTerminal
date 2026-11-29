//! The Commands palette: every command of the keymap, found by its words, run where its keys would run it.

use ely_gpui_component::{
    buttons::{ButtonVariant, IconButton},
    i18n::text,
    navigation::{Command as Row, CommandPalette},
    primitives::IconName,
    theme::ControlSize,
};
use gpui::{App, Context, Div, FocusHandle, ParentElement, Styled, Window, WindowHandle, div};

use super::Workspace;
use crate::{
    keymap::{self, Command},
    settings::{SettingsStore, window::SettingsWindow},
    term::input::FIND_INPUT,
};

impl Workspace {
    /// The sessions column's keyboard button, which opens the palette.
    pub(super) fn commands_button(&self, cx: &mut Context<Self>) -> IconButton {
        let this = cx.entity();
        IconButton::new("commands", IconName::Keyboard)
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            .tooltip(text(cx, "et.session.commands", &[]))
            .on_click(move |_, _, cx| {
                this.update(cx, |this, cx| {
                    log::info!("app: the Commands palette opens");
                    this.commands = true;
                    cx.notify();
                })
            })
    }

    /// The window's content with the palette over it while open, outside the workspace's key context, so its keys stay the palette's.
    pub(super) fn with_commands(&self, root: Div, cx: &mut Context<Self>) -> Div {
        crate::interface::dress(div(), cx)
            .relative()
            .size_full()
            .child(root)
            .children(self.commands_palette(cx))
    }

    /// The palette while open: each command a press can run now, in its group with its keys.
    fn commands_palette(&self, cx: &mut Context<Self>) -> Option<CommandPalette> {
        if !self.commands {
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
                this.commands = false;
                cx.notify();
            })
        });
        for group in all.chunk_by(|a, b| a.group == b.group) {
            let rows = group
                .iter()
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

#[cfg(test)]
mod tests {
    use super::*;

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
