use alacritty_terminal::term::TermMode;

use super::*;

/// A command turns on mouse tracking, focus reporting and a hidden cursor; the shell's command end turns them off, and the shell's own modes stand.
fn a_command_s_modes_go_at_its_end(shell: &str, marks: &[Mark]) {
    let mut run = Run::start(&installed(shell), &[]);
    run.ends("printf '\\033[?1003h\\033[?1004h\\033[?25l'", marks);
    let mode = *run.pty.term.lock().mode();
    assert!(
        !mode.intersects(TermMode::MOUSE_MOTION | TermMode::FOCUS_IN_OUT),
        "{mode:?}"
    );
    assert!(mode.contains(TermMode::SHOW_CURSOR), "{mode:?}");
    if shell == "fish" {
        run.until("fish's own kitty flags", |run| {
            let mode = *run.pty.term.lock().mode();
            mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL)
        });
    }
    run.finish();
}

#[test]
fn zsh_s_command_end_resets_what_it_left() {
    a_command_s_modes_go_at_its_end("zsh", &ended(0));
}

#[test]
fn bash_s_command_end_resets_what_it_left() {
    // macOS's bash 3.2 marks no command's start, but its D ends the command.
    a_command_s_modes_go_at_its_end("bash", &bash_ended(bash_ps0("bash"), 0));
}

#[test]
fn macos_bash_3_2_s_command_end_resets_what_it_left() {
    if Path::new("/bin/bash").exists() && !bash_ps0("/bin/bash") {
        a_command_s_modes_go_at_its_end("/bin/bash", &bash_ended(false, 0));
    }
}

#[test]
fn fish_s_command_end_resets_what_it_left_and_keeps_its_own() {
    a_command_s_modes_go_at_its_end("fish", &ended(0));
}
