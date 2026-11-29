use alacritty_terminal::term::TermMode;

use super::*;

/// A command turns on mouse tracking, focus reporting and a hidden cursor; a command end the shell started turns them off, and the shell's own modes stand.
fn a_command_s_modes_go_at_its_end(shell: &str, marks: &[Mark], resets: bool) {
    let mut run = Run::start(&installed(shell), &[]);
    run.ends("printf '\\033[?1003h\\033[?1004h\\033[?25l'", marks);
    let mode = *run.pty.term.lock().mode();
    for left in [TermMode::MOUSE_MOTION, TermMode::FOCUS_IN_OUT] {
        assert_eq!(mode.contains(left), !resets, "{left:?} in {mode:?}");
    }
    assert_eq!(mode.contains(TermMode::SHOW_CURSOR), resets, "{mode:?}");
    // fish asks for kitty's keys from 4.0; older ones, as Ubuntu 24.04's 3.7, ask none.
    if shell == "fish" && fish_major() >= 4 {
        run.until("fish's own kitty flags", |run| {
            let mode = *run.pty.term.lock().mode();
            mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL)
        });
    }
    run.finish();
}

/// The installed fish's major version.
fn fish_major() -> u32 {
    let version = std::process::Command::new(installed("fish"))
        .args(["--no-config", "-c", "string split . $version"])
        .output()
        .expect("fish runs");
    let text = String::from_utf8(version.stdout).expect("utf-8");
    text.lines()
        .next()
        .and_then(|major| major.trim().parse().ok())
        .expect("a version")
}

#[test]
fn zsh_s_command_end_resets_what_it_left() {
    a_command_s_modes_go_at_its_end("zsh", &ended(0), true);
}

#[test]
fn bash_s_command_end_resets_what_it_left() {
    // macOS's bash 3.2 marks no command's start, so its D ends none.
    let ps0 = bash_ps0("bash");
    a_command_s_modes_go_at_its_end("bash", &bash_ended(ps0, 0), ps0);
}

#[test]
fn macos_bash_3_2_s_command_end_resets_nothing() {
    if Path::new("/bin/bash").exists() && !bash_ps0("/bin/bash") {
        a_command_s_modes_go_at_its_end("/bin/bash", &bash_ended(false, 0), false);
    }
}

#[test]
fn fish_s_command_end_resets_what_it_left_and_keeps_its_own() {
    a_command_s_modes_go_at_its_end("fish", &ended(0), true);
}
