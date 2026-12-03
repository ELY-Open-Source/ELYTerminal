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
    if shell == "fish" && fish_version() >= (4, 0) {
        run.until("fish's own kitty flags", |run| {
            let mode = *run.pty.term.lock().mode();
            mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL)
        });
    }
    run.finish();
}

/// The installed fish's major and minor version.
fn fish_version() -> (u32, u32) {
    let version = std::process::Command::new(installed("fish"))
        .args(["--no-config", "-c", "string split . $version"])
        .output()
        .expect("fish runs");
    let text = String::from_utf8(version.stdout).expect("utf-8");
    let mut parts = text
        .lines()
        .map(|part| part.trim().parse().expect("a version"));
    (
        parts.next().expect("a major"),
        parts.next().expect("a minor"),
    )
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

/// Whether a program tracks the mouse's motion now.
fn tracks(run: &Run) -> bool {
    run.pty.term.lock().mode().contains(TermMode::MOUSE_MOTION)
}

#[test]
fn the_first_of_two_commands_sent_at_once_resets_before_the_second_ends() {
    for shell in ["zsh", "bash"] {
        if shell == "bash" && !bash_ps0("bash") {
            continue;
        }
        let mut run = Run::start(&installed(shell), &[]);
        let first = [Mark::Prompt(Click::Arrows), Mark::Input];
        run.until("the first prompt", |run| ends_like(&run.marks, &first));
        let from = run.marks.len();
        run.send("printf '\\033[?1003h'\rsleep 2");
        run.lines += 1;
        let second = [&ended(0)[..], &[Mark::Output]].concat();
        run.until("the second command's start", |run| {
            ends_like(&run.marks[from..], &second)
        });
        // The parser meets what the tap read.
        std::thread::sleep(Duration::from_millis(300));
        assert!(!tracks(&run), "{shell}: the first command's mode stays");
        run.until("the second command's end", |run| {
            ends_like(&run.marks[from..], &ended(0))
        });
        run.finish();
    }
}

#[test]
fn a_nested_fish_s_command_end_leaves_zsh_s_line_its_reset() {
    // fish marks its own prompts' ends from 4.3; Ubuntu 24.04's 3.7 marks none.
    let (major, minor) = fish_version();
    if (major, minor) < (4, 3) {
        eprintln!("fish {major}.{minor} marks no prompt of its own; nothing to nest");
        return;
    }
    let mut run = Run::start(&installed("zsh"), &[]);
    let prompt = [Mark::Prompt(Click::Arrows), Mark::Input];
    run.until("the first prompt", |run| ends_like(&run.marks, &prompt));
    let from = run.marks.len();
    run.send("fish --no-config; printf '\\033[?1003h'; read -r line");
    run.until("fish's prompt", |run| {
        run.marks.len() > from + 1 && ends_like(&run.marks, &prompt)
    });
    let nested = run.marks.len();
    run.send("true");
    run.until("fish's command end", |run| {
        run.marks.len() > nested + 2 && ends_like(&run.marks, &prompt)
    });
    run.send("exit");
    run.lines -= 2;
    run.until("the rest of zsh's line", tracks);
    run.pty.write(b"done\r".to_vec());
    run.until("zsh's reset", |run| !tracks(run));
    run.finish();
}

#[cfg(target_os = "macos")]
#[test]
fn a_program_s_c_under_macos_bash_3_2_lets_its_d_reset_nothing() {
    if bash_ps0("/bin/bash") {
        return;
    }
    let mut run = Run::start("/bin/bash", &[]);
    run.ends("printf '\\033]133;C\\007\\033[?1003h'", &ended(0)[..]);
    std::thread::sleep(Duration::from_millis(300));
    assert!(tracks(&run), "bash 3.2's D reset");
    run.finish();
}

#[test]
fn a_shell_that_exports_every_variable_hands_no_child_its_token() {
    // bash reads one or the other.
    let bash = [(".bashrc", "set -a\n"), (".bash_profile", "set -a\n")];
    let rcs = [
        ("zsh", &[(".zshenv", "setopt allexport\n")][..]),
        ("bash", &bash[..]),
    ];
    for (shell, files) in rcs {
        let mut run = Run::start(&installed(shell), files);
        let marks = match shell {
            "bash" => bash_ended(bash_ps0("bash"), 0),
            _ => ended(0).to_vec(),
        };
        run.ends(
            "echo ELY-$(env | grep -c -e ';ely=' -e '^ELY_MARK=')-HELD",
            &marks,
        );
        assert!(run.shows("ELY-0-HELD"), "{shell}:\n{}", run.screen());
        run.ends("echo ELY-$(env | grep -c '^_ely_ran=')-SET", &marks);
        assert!(
            run.shows("ELY-1-SET"),
            "{shell} exports all:\n{}",
            run.screen()
        );
        // The token still marks the shell's own commands.
        if shell == "zsh" || bash_ps0("bash") {
            run.ends("printf '\\033[?1003h'", &marks);
            run.until("the reset", |run| !tracks(run));
        }
        run.finish();
    }
}
