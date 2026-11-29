//! Input modes reset through a real pty: asked, and at the shell's prompt after a command.

use super::*;
use crate::term::drop::Quote;

#[test]
fn a_reset_reaches_a_silent_program_s_terminal() {
    let script = "printf '\\033[?1003h\\033[?1006h\\033[?25l'; exec sleep 30";
    let launch = Launch {
        program: Some(("/bin/sh".into(), vec!["-c".into(), script.into()])),
        cwd: std::env::temp_dir(),
        env: Vec::new(),
        reports: false,
        quote: Quote::Posix,
    };
    let (pty, _events) =
        spawn(&launch, (20, 4), (8, 16), config(&Settings::default())).expect("sh starts");
    let until = |tracking: bool| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while pty
            .term
            .lock()
            .mode()
            .contains(alacritty_terminal::term::TermMode::MOUSE_MOTION)
            != tracking
        {
            assert!(std::time::Instant::now() < deadline, "tracking {tracking}");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    until(true);
    let before = (
        Default::default(),
        alacritty_terminal::term::TermMode::empty(),
    );
    pty.wake.ask(before, pty.pid);
    until(false);
    assert!(
        pty.term
            .lock()
            .mode()
            .contains(alacritty_terminal::term::TermMode::SHOW_CURSOR)
    );
}

#[test]
fn the_shell_s_prompt_after_a_command_turns_off_what_it_left() {
    crate::testlog::init();
    let script = "printf '\\033]133;C\\007\\033[?1003h'; sleep 0.3; printf '\\033]133;D;0\\007\\033]133;A;aid=elyterminal\\007'\r";
    let args = ["--norc", "--noprofile", "-i"].map(String::from).to_vec();
    let launch = Launch {
        program: Some(("/bin/bash".into(), args)),
        cwd: std::env::temp_dir(),
        env: vec![("HISTFILE".into(), String::new())],
        reports: false,
        quote: Quote::Posix,
    };
    let (pty, mut events) =
        spawn(&launch, (20, 4), (8, 16), config(&Settings::default())).expect("bash starts");
    std::thread::sleep(std::time::Duration::from_secs(1));
    pty.write(script.as_bytes().to_vec());
    let mut modes = Vec::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while modes.len() < 2 && std::time::Instant::now() < deadline {
        match events.try_recv() {
            Ok(PtyEvent::Mouse(mode)) => modes.push(mode.tracking),
            Ok(_) => {}
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(10)),
        }
    }
    use crate::term::mouse::Tracking;
    assert_eq!(modes, [Tracking::Any, Tracking::Off]);
    let mode = *pty.term.lock().mode();
    assert!(
        !mode.contains(alacritty_terminal::term::TermMode::MOUSE_MOTION),
        "{mode:?}"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn the_login_shell_s_named_command_end_is_its_own() {
    // login sets HOME again, so only zsh's ZDOTDIR and fish's XDG folders keep the user's setup out.
    let shell = crate::term::unix::login_shell_path().expect("the login shell");
    if !["zsh", "fish"].contains(&shell.rsplit('/').next().unwrap_or_default()) {
        eprintln!("skipped: the login shell {shell} would read the user's own setup");
        return;
    }
    let dotdir = std::env::temp_dir().join(format!("ely-reset-login-{}", std::process::id()));
    std::fs::create_dir_all(&dotdir).expect("an empty home");
    let home = dotdir.display().to_string();
    let launch = Launch {
        program: None,
        cwd: std::env::temp_dir(),
        env: vec![
            ("ZDOTDIR".into(), home.clone()),
            ("XDG_CONFIG_HOME".into(), home.clone()),
            ("XDG_DATA_HOME".into(), home),
            ("HISTFILE".into(), String::new()),
        ],
        reports: false,
        quote: Quote::Posix,
    };
    let (pty, _events) =
        spawn(&launch, (40, 4), (8, 16), config(&Settings::default())).expect("login starts");
    std::thread::sleep(std::time::Duration::from_secs(1));
    let marks = "printf '\\033]133;C;aid=elyterminal\\007\\033[?1003h'; sleep 0.3; \
                 printf '\\033]133;D;0;aid=elyterminal\\007'\r";
    pty.write(marks.as_bytes().to_vec());
    let motion = alacritty_terminal::term::TermMode::MOUSE_MOTION;
    let until = |on: bool| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while pty.term.lock().mode().contains(motion) != on {
            assert!(std::time::Instant::now() < deadline, "tracking {on}");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    until(true);
    until(false);
    std::fs::remove_dir_all(&dotdir).expect("the home goes");
}
