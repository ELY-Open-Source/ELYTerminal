//! The sessions column's Commands menu: every command of the keymap, a submenu a group, each with its first key.

use ely_gpui_component::{
    i18n::text,
    menus::{Menu, MenuItem, OverflowMenu},
    primitives::IconName,
};
use gpui::{App, Entity, SharedString};

use super::{Command, commands, input, workspace};
use crate::{settings::SettingsStore, workspace::Workspace};

/// A command's words, a session's number among them.
pub fn title(command: &Command, cx: &App) -> SharedString {
    let number = command.number.map(|number| number.to_string());
    match &number {
        Some(number) => text(cx, command.label, &[("number", number)]),
        None => text(cx, command.label, &[]),
    }
}

/// Whether a press runs it: the find box's and Settings' own run where no menu reaches, so their rows show disabled.
fn runs(command: &Command) -> bool {
    let main = |context| context == workspace::CONTEXT || context == input::CONTEXT;
    command.context.is_none_or(main)
}

/// The menu, each row run in the shown terminal as its keys would run it there.
pub fn menu(workspace: &Entity<Workspace>, cx: &App) -> OverflowMenu {
    let shortcuts = &SettingsStore::get(cx).shortcuts;
    let commands = commands();
    let mut menu = Menu::new();
    for group in commands.chunk_by(|a, b| a.group == b.group) {
        let rows: Vec<MenuItem> = group
            .iter()
            .map(|command| {
                let keys = command.keys(shortcuts, &commands);
                let row = MenuItem::new(title(command, cx));
                let row = match keys.first() {
                    Some(key) => row.keys(key.clone()),
                    None => row,
                };
                if !runs(command) {
                    return row.disabled(true);
                }
                let (workspace, action, name) = (
                    workspace.clone(),
                    command.action.boxed_clone(),
                    command.name.clone(),
                );
                row.on_click(move |window, cx| {
                    log::info!("app: {name} from the Commands menu");
                    // The keys reach it there, as a press on the terminal gives them.
                    if let Some(focus) = workspace.read(cx).shown_focus(cx) {
                        window.focus(&focus, cx);
                    }
                    window.dispatch_action(action.boxed_clone(), cx);
                })
            })
            .collect();
        // A group a submenu, so the menu stays shorter, since Ely's does not scroll.
        let rows = rows.into_iter().fold(Menu::new(), Menu::item);
        menu = menu.item(MenuItem::submenu(text(cx, group[0].group, &[]), rows));
    }
    OverflowMenu::new("commands", menu)
        .icon(IconName::Keyboard)
        .tooltip(text(cx, "et.session.commands", &[]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_runs_what_the_main_window_takes() {
        let commands = commands();
        let runs = |name: &str| runs(commands.iter().find(|c| c.name == name).expect(name));
        for name in [
            "new_session",
            "session_8",
            "last_session",
            "copy",
            "next_prompt",
            "quit",
        ] {
            assert!(runs(name), "{name}");
        }
        for name in ["find_newer", "close_settings"] {
            assert!(!runs(name), "{name}");
        }
    }
}
