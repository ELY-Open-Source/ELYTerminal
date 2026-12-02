//! Every command, its words and its own keys on each system.

use super::*;
use crate::term::input::ResetModes;

/// Every command, in the order Settings lists them.
pub fn commands() -> Vec<Command> {
    let mac = cfg!(target_os = "macos");
    let on = |mac_keys: &[&'static str], other: &[&'static str]| {
        if mac { mac_keys } else { other }.to_vec()
    };
    let command = |name: &str, group, label, context, own, action: Box<dyn Action>| Command {
        name: name.to_string(),
        group,
        label,
        number: None,
        context,
        own,
        action,
    };
    let (main, term, find) = (
        Some(workspace::CONTEXT),
        Some(input::CONTEXT),
        Some(input::FIND_INPUT),
    );
    let (sessions, edit, view, app) = (
        "et.keys.sessions",
        "et.keys.edit",
        "et.keys.view",
        "et.keys.app",
    );
    let digits = on(
        &[
            "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9",
        ],
        &[
            "alt-1", "alt-2", "alt-3", "alt-4", "alt-5", "alt-6", "alt-7", "alt-8", "alt-9",
        ],
    );
    // Windows' own Insert keys, as Windows Terminal binds them.
    let (copy, paste) = if cfg!(windows) {
        (
            vec!["ctrl-shift-c", "ctrl-insert"],
            vec!["ctrl-shift-v", "ctrl-v", "shift-insert"],
        )
    } else {
        (
            on(&["cmd-c"], &["ctrl-shift-c"]),
            on(&["cmd-v"], &["ctrl-shift-v"]),
        )
    };
    let mut all = vec![
        command(
            "new_session",
            sessions,
            "et.session.new",
            main,
            on(&["cmd-t"], &["ctrl-shift-t"]),
            Box::new(NewSession),
        ),
        command(
            "close_session",
            sessions,
            "et.session.close",
            main,
            on(&["cmd-w"], &["ctrl-shift-w"]),
            Box::new(CloseSession),
        ),
        command(
            "next_session",
            sessions,
            "et.keys.next_session",
            main,
            vec!["ctrl-tab"],
            Box::new(NextSession),
        ),
        command(
            "previous_session",
            sessions,
            "et.keys.previous_session",
            main,
            vec!["ctrl-shift-tab"],
            Box::new(PreviousSession),
        ),
        command(
            "switch_session",
            sessions,
            "et.keys.switch_session",
            main,
            on(&["cmd-p"], &["ctrl-shift-s"]),
            Box::new(workspace::switch::SwitchSession),
        ),
    ];
    all.extend((0..PLACES).map(|place| Command {
        number: Some(place + 1),
        ..command(
            &format!("session_{}", place + 1),
            sessions,
            "et.keys.session",
            main,
            vec![digits[place]],
            Box::new(SelectSession(place)),
        )
    }));
    all.extend([
        command(
            "last_session",
            sessions,
            "et.keys.last_session",
            main,
            vec![digits[PLACES]],
            Box::new(LastSession),
        ),
        command(
            "split_right",
            sessions,
            "et.keys.split_right",
            main,
            on(&["cmd-d"], &["ctrl-shift-e"]),
            Box::new(SplitRight),
        ),
        command(
            "split_down",
            sessions,
            "et.keys.split_down",
            main,
            on(&["cmd-shift-d"], &["ctrl-shift-o"]),
            Box::new(SplitDown),
        ),
        command(
            "next_pane",
            sessions,
            "et.keys.next_pane",
            main,
            on(&["cmd-]"], &["ctrl-shift-n"]),
            Box::new(NextPane),
        ),
        command(
            "previous_pane",
            sessions,
            "et.keys.previous_pane",
            main,
            on(&["cmd-["], &["ctrl-shift-p"]),
            Box::new(PreviousPane),
        ),
    ]);
    #[rustfmt::skip]
    let moves = [
        (Toward::Left, "move_pane_left", "et.keys.move_pane_left", "cmd-alt-left", "ctrl-shift-alt-left"),
        (Toward::Right, "move_pane_right", "et.keys.move_pane_right", "cmd-alt-right", "ctrl-shift-alt-right"),
        (Toward::Up, "move_pane_up", "et.keys.move_pane_up", "cmd-alt-up", "ctrl-shift-alt-up"),
        (Toward::Down, "move_pane_down", "et.keys.move_pane_down", "cmd-alt-down", "ctrl-shift-alt-down"),
    ];
    all.extend(moves.map(|(toward, name, label, mac_key, key)| {
        let keys = on(&[mac_key], &[key]);
        command(
            name,
            sessions,
            label,
            main,
            keys,
            Box::new(MovePane(toward)),
        )
    }));
    all.extend([
        command("copy", edit, "et.keys.copy", term, copy, Box::new(Copy)),
        command("paste", edit, "et.keys.paste", term, paste, Box::new(Paste)),
        command(
            "select_all",
            edit,
            "et.keys.select_all",
            term,
            on(&["cmd-a"], &["ctrl-shift-a"]),
            Box::new(SelectAll),
        ),
        command(
            "find",
            edit,
            "et.keys.find",
            term,
            on(&["cmd-f"], &["ctrl-shift-f"]),
            Box::new(Find),
        ),
        command(
            "find_newer",
            edit,
            "et.keys.find_newer",
            find,
            vec!["shift-enter"],
            Box::new(FindNewer),
        ),
        command(
            "clear",
            edit,
            "et.keys.clear",
            term,
            on(&["cmd-k"], &["ctrl-shift-k"]),
            Box::new(Clear),
        ),
        command(
            "reset_modes",
            edit,
            "et.keys.reset_modes",
            term,
            on(&["cmd-r"], &["ctrl-shift-r"]),
            Box::new(ResetModes),
        ),
        command(
            "previous_prompt",
            view,
            "et.keys.previous_prompt",
            term,
            on(&["cmd-up", "cmd-shift-up"], &["ctrl-shift-up"]),
            Box::new(PreviousPrompt),
        ),
        command(
            "next_prompt",
            view,
            "et.keys.next_prompt",
            term,
            on(&["cmd-down", "cmd-shift-down"], &["ctrl-shift-down"]),
            Box::new(NextPrompt),
        ),
        command(
            "toggle_sessions",
            view,
            "et.keys.toggle_sessions",
            main,
            on(&["cmd-b"], &["ctrl-shift-b"]),
            Box::new(ToggleSessions),
        ),
        command(
            "toggle_panel",
            view,
            "et.keys.toggle_panel",
            main,
            on(&["cmd-alt-b"], &["ctrl-shift-alt-b"]),
            Box::new(TogglePanel),
        ),
        command(
            "bigger",
            view,
            "et.keys.bigger",
            None,
            on(&["cmd-=", "cmd-+"], &["ctrl-=", "ctrl-+"]),
            Box::new(Bigger),
        ),
        command(
            "smaller",
            view,
            "et.keys.smaller",
            None,
            on(&["cmd--"], &["ctrl--"]),
            Box::new(Smaller),
        ),
        command(
            "reset_size",
            view,
            "et.keys.reset_size",
            None,
            on(&["cmd-0"], &["ctrl-0"]),
            Box::new(ResetSize),
        ),
        command(
            "open_commands",
            app,
            "et.keys.open_commands",
            main,
            on(&["cmd-shift-p"], &["ctrl-shift-space"]),
            Box::new(workspace::switch::OpenCommands),
        ),
        command(
            "settings",
            app,
            "et.settings.title",
            None,
            on(&["cmd-,"], &["ctrl-,"]),
            Box::new(OpenSettings),
        ),
        command(
            "close_settings",
            app,
            "et.keys.close_settings",
            Some(window::CONTEXT),
            on(&["cmd-w"], &["ctrl-shift-w"]),
            Box::new(CloseSettings),
        ),
        command(
            "full_screen",
            app,
            "et.keys.full_screen",
            None,
            on(&["ctrl-cmd-f"], &["f11"]),
            Box::new(ToggleFullScreen),
        ),
        command(
            "minimize",
            app,
            "et.keys.minimize",
            None,
            on(&["cmd-m"], &[]),
            Box::new(Minimize),
        ),
        command(
            "quit",
            app,
            "et.keys.quit",
            None,
            on(&["cmd-q"], &["ctrl-shift-q"]),
            Box::new(Quit),
        ),
    ]);
    all
}
