//! Keys pressed while Switch session is open, in a window with real sessions.

use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{Entity, Focusable, TestAppContext, VisualTestContext};

use super::*;
use crate::{
    keymap::{self, Shortcuts},
    sessions::Program,
    settings::{Settings, SettingsStore},
    term::{Launch, PtyEvent, Quote, config, spawn},
};

/// A window of sessions, and what keeps them quiet.
struct Opened<'a> {
    workspace: Entity<Workspace>,
    cx: &'a mut VisualTestContext,
    _silent: Vec<UnboundedSender<PtyEvent>>,
}

/// A session per name, the first shown, the palette open.
fn opened<'a>(names: &[&str], cx: &'a mut TestAppContext) -> Opened<'a> {
    opened_with(names, Shortcuts::new(), cx)
}

/// The same, with `shortcuts` in the settings.
fn opened_with<'a>(names: &[&str], shortcuts: Shortcuts, cx: &'a mut TestAppContext) -> Opened<'a> {
    keymap::check(&shortcuts).expect("the settings take the keys");
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    let program = if cfg!(windows) { "cmd.exe" } else { "/bin/cat" };
    let mut silent = Vec::new();
    // The pty's own thread must not wake the test's executor, so each view hears a channel nothing sends on.
    let mut started = || {
        let launch = Launch {
            program: Some((program.into(), Vec::new())),
            cwd: folder.clone(),
            env: Vec::new(),
            reports: false,
            quote: Quote::Posix,
        };
        let (pty, _) = spawn(&launch, (80, 24), (8, 16), config(&Settings::default()))
            .expect("the program starts");
        let (sender, events) = unbounded();
        silent.push(sender);
        (pty, events, launch)
    };
    cx.update(|cx| {
        ely_gpui_component::init_for_tests(cx);
        // Nothing here saves, so the file is never made.
        let file = folder.join("switch-test-settings.json");
        // The default follows Omarchy where it is installed, which only the app's start loads.
        let settings = Settings {
            theme: "catppuccin-mocha".into(),
            shortcuts,
            ..Settings::default()
        };
        cx.set_global(SettingsStore::new(settings, file));
        crate::i18n::init(cx);
        crate::menus::init(cx);
        keymap::init(cx);
    });
    let first = started();
    let (workspace, cx) =
        cx.add_window_view(|window, cx| Workspace::new(first, Program::default(), window, cx));
    workspace.update_in(cx, |this, window, cx| {
        for _ in 1..names.len() {
            this.add(started(), Program::default(), window, cx);
        }
        for (session, name) in this.sessions.iter_mut().zip(names) {
            session.name = name.to_string();
        }
        this.open_palette(Palette::Sessions, cx);
    });
    cx.run_until_parked();
    Opened {
        workspace,
        cx,
        _silent: silent,
    }
}

impl Opened<'_> {
    /// Presses the first key `command` has of its own.
    fn press(&mut self, command: &str) {
        let commands = keymap::commands();
        let command = (commands.iter().find(|c| c.name == command)).expect("a command");
        self.cx
            .simulate_keystrokes(&command.keys(&Shortcuts::new(), &commands)[0]);
    }

    /// The open palette, the session shown, and whether its terminal has the keys.
    fn state(&mut self) -> (Option<Palette>, usize, bool) {
        self.workspace.update_in(self.cx, |this, window, cx| {
            let terminal = this.sessions[this.active].terminal().focus_handle(cx);
            (this.palette.open, this.active, terminal.is_focused(window))
        })
    }
}

#[gpui::test]
fn a_session_s_key_switches_to_it_and_closes_the_palette(cx: &mut TestAppContext) {
    let mut window = opened(&["one", "two", "three"], cx);
    assert_eq!(window.state(), (Some(Palette::Sessions), 0, false));
    window.press("session_3");
    assert_eq!(window.state(), (None, 2, true));
}

#[gpui::test]
fn the_last_session_s_key_switches_to_it_and_closes_the_palette(cx: &mut TestAppContext) {
    let mut window = opened(&["one", "two", "three"], cx);
    window.press("last_session");
    assert_eq!(window.state(), (None, 2, true));
}

#[gpui::test]
fn a_key_past_the_last_session_leaves_the_palette_open(cx: &mut TestAppContext) {
    let mut window = opened(&["one", "two", "three"], cx);
    window.press("session_4");
    assert_eq!(window.state(), (Some(Palette::Sessions), 0, false));
}

#[gpui::test]
fn a_bare_digit_filters_by_name(cx: &mut TestAppContext) {
    let mut window = opened(&["one", "two", "2nd build"], cx);
    window.cx.simulate_input("2");
    assert_eq!(window.state(), (Some(Palette::Sessions), 0, false));
    window.cx.simulate_keystrokes("enter");
    assert_eq!(window.state(), (None, 2, true), "the one row left");
}

#[gpui::test]
fn commands_key_opens_its_palette_in_the_switcher_s_place(cx: &mut TestAppContext) {
    let mut window = opened(&["one", "two", "three"], cx);
    window.press("open_commands");
    assert_eq!(window.state(), (Some(Palette::Commands), 0, false));
}

#[gpui::test]
fn each_session_s_own_keys_are_usable(cx: &mut TestAppContext) {
    let window = opened(&["one"], cx);
    let commands = keymap::commands();
    let places = (1..=PLACES).map(|place| format!("session_{place}"));
    for name in places.chain(["last_session".to_string()]) {
        let command = commands.iter().find(|c| c.name == name).expect("a command");
        let own = command.keys(&Shortcuts::new(), &commands);
        assert!(!own.is_empty(), "{name}");
        window.cx.update(|_, cx| assert_eq!(usable(&name, cx), own));
    }
}

/// Keys the settings take for a session, though the filter or its list takes them first.
const TAKEN: [&str; 7] = ["enter", "down", "up", "escape", "backspace", "home", "b"];

#[gpui::test]
fn a_row_shows_only_the_keys_that_switch(cx: &mut TestAppContext) {
    let keys: Vec<_> = (TAKEN.iter().chain(&["ctrl-alt-b"]))
        .map(|key| key.to_string())
        .collect();
    let shortcuts = Shortcuts::from([("session_3".to_string(), keys)]);
    let mut window = opened_with(&["one", "two", "three"], shortcuts, cx);
    let shown = window.cx.update(|_, cx| usable("session_3", cx));
    assert_eq!(shown, ["ctrl-alt-b"]);
    window.cx.simulate_keystrokes("ctrl-alt-b");
    assert_eq!(window.state(), (None, 2, true));
    for key in TAKEN {
        window.workspace.update_in(window.cx, |this, window, cx| {
            this.select(0, window, cx);
            this.open_palette(Palette::Sessions, cx);
        });
        window.cx.run_until_parked();
        window.cx.simulate_keystrokes(key);
        assert_ne!(window.state().1, 2, "{key} went to the filter or its list");
        window.workspace.update(window.cx, |this, cx| {
            this.close_palette(Palette::Sessions, cx)
        });
        window.cx.run_until_parked();
    }
}
