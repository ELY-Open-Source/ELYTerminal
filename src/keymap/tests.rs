use collections::HashMap;

use gpui::{DummyKeyboardMapper, KeybindingKeystroke, PlatformKeyboardMapper};

use super::*;

fn chosen(pairs: &[(&str, &[&str])]) -> Shortcuts {
    pairs
        .iter()
        .map(|(name, keys)| {
            let keys = keys.iter().map(|key| key.to_string()).collect();
            (name.to_string(), keys)
        })
        .collect()
}

#[test]
fn the_commands_own_keys_clash_nowhere() {
    check(&Shortcuts::new(), &DummyKeyboardMapper).expect("the table holds no clash");
    let commands = commands();
    let mut names: Vec<_> = commands.iter().map(|command| &command.name).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), commands.len(), "each name once");
}

#[test]
fn full_screen_is_ctrl_cmd_f_on_macos_and_f11_elsewhere() {
    let full = commands()
        .into_iter()
        .find(|command| command.name == "full_screen")
        .expect("full_screen");
    let own = if cfg!(target_os = "macos") {
        "ctrl-cmd-f"
    } else {
        "f11"
    };
    assert_eq!(
        full.keys(&Shortcuts::new(), &commands(), &DummyKeyboardMapper),
        [own]
    );
}

#[test]
fn a_chosen_key_replaces_a_command_s_own() {
    let shortcuts = chosen(&[("new_session", &["ctrl-alt-n"]), ("quit", &[])]);
    check(&shortcuts, &DummyKeyboardMapper).expect("a free key and an unbound command");
    let commands = commands();
    let keys = |name: &str| {
        let command = commands.iter().find(|command| command.name == name);
        command
            .expect("a command")
            .keys(&shortcuts, &commands, &DummyKeyboardMapper)
    };
    assert_eq!(keys("new_session"), ["ctrl-alt-n"]);
    assert!(keys("quit").is_empty());
    assert!(!keys("copy").is_empty(), "the rest keep their own");
}

#[test]
fn a_key_chosen_twice_in_one_window_is_refused() {
    check(
        &chosen(&[
            ("clear", &["shift-ctrl-alt-x"]),
            ("copy", &["alt-ctrl-shift-x"]),
        ]),
        &DummyKeyboardMapper,
    )
    .expect_err("one key spelled twice");
    // Settings and the main window never hold focus together.
    check(
        &chosen(&[
            ("close_settings", &["ctrl-alt-q"]),
            ("clear", &["ctrl-alt-q"]),
        ]),
        &DummyKeyboardMapper,
    )
    .expect("apart");
    // An app-wide key meets both.
    check(
        &chosen(&[
            ("quit", &["ctrl-alt-q"]),
            ("close_settings", &["ctrl-alt-q"]),
        ]),
        &DummyKeyboardMapper,
    )
    .expect_err("quit runs everywhere");
}

#[test]
fn a_command_s_own_key_yields_to_one_the_settings_give_another() {
    let commands = commands();
    let own = |name: &str| {
        let command = commands.iter().find(|command| command.name == name);
        command
            .expect("a command")
            .keys(&Shortcuts::new(), &commands, &DummyKeyboardMapper)[0]
            .clone()
    };
    // A 0.2.4 file may give a key a newer release takes, as F11 or a pane's.
    let (full, split) = (own("full_screen"), own("split_right"));
    let shortcuts = chosen(&[("clear", &[full.as_str()]), ("copy", &[split.as_str()])]);
    check(&shortcuts, &DummyKeyboardMapper).expect("the settings' keys win");
    let keys = |name: &str| {
        let command = commands.iter().find(|command| command.name == name);
        command
            .expect("a command")
            .keys(&shortcuts, &commands, &DummyKeyboardMapper)
    };
    assert_eq!(keys("clear"), [full]);
    assert!(keys("full_screen").is_empty(), "{:?}", keys("full_screen"));
    assert!(!keys("split_right").contains(&split));
    // Another window's own key stays.
    let close = own("close_session");
    let apart = chosen(&[("close_settings", &[close.as_str()])]);
    let command = commands
        .iter()
        .find(|command| command.name == "close_session");
    assert_eq!(
        command
            .expect("close_session")
            .keys(&apart, &commands, &DummyKeyboardMapper),
        [close]
    );
}

#[test]
fn what_is_no_command_or_no_key_is_refused() {
    assert!(check(&chosen(&[("fly", &["ctrl-alt-f"])]), &DummyKeyboardMapper).is_err());
    for key in [
        "",
        "ctrl-",
        "ctrl-shift",
        "ctrl-a b",
        "hyper-c",
        "f6",
        "shift-tab",
    ] {
        assert!(
            check(&chosen(&[("copy", &[key])]), &DummyKeyboardMapper).is_err(),
            "{key:?}"
        );
    }
}

/// Windows' fold of Shift and a digit or symbol into the shifted character, on two keys.
struct Fold;

impl PlatformKeyboardMapper for Fold {
    fn map_key_equivalent(&self, mut stroke: Keystroke, _: bool) -> KeybindingKeystroke {
        let shifted = match stroke.key.as_str() {
            "4" => "$",
            "=" => "+",
            _ => return KeybindingKeystroke::from_keystroke(stroke),
        };
        if stroke.modifiers.shift {
            stroke.modifiers.shift = false;
            stroke.key = shifted.into();
        }
        KeybindingKeystroke::from_keystroke(stroke)
    }

    fn get_key_equivalents(&self) -> Option<&HashMap<char, char>> {
        None
    }
}

#[test]
fn keys_compare_as_the_mapper_binds_them() {
    let clash = chosen(&[("smaller", &["ctrl-shift-4"]), ("bigger", &["ctrl-$"])]);
    check(&clash, &DummyKeyboardMapper).expect("apart as written");
    let error = check(&clash, &Fold).expect_err("one chord on this keyboard");
    assert_eq!(
        error.to_string(),
        "shortcuts: ctrl-shift-4 and ctrl-$ both press ctrl-$, which runs bigger already, so smaller cannot take it"
    );
    let folded = chosen(&[("smaller", &["ctrl-shift-="])]);
    check(&folded, &Fold).expect("Bigger's own key yields");
    let commands = commands();
    let bigger = commands.iter().find(|command| command.name == "bigger");
    let keys = bigger.expect("bigger").keys(&folded, &commands, &Fold);
    assert!(!keys.contains(&"ctrl-+".to_string()), "{keys:?}");
}
