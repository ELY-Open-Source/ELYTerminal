use super::*;

#[test]
fn an_unnamed_prompt_is_held_by_its_group_as_its_leader_reads() {
    let (shell, program) = (
        |_: Option<i32>, _: Click| true,
        |_: Option<i32>, _: Click| false,
    );
    let (fish, plain) = (
        |_: Option<i32>, click: Click| click != Click::Arrows,
        Click::Arrows,
    );
    // fish's or another unnamed prompt, held by the shell.
    assert_eq!(
        prompter(plain, Some(10), 10, false, &program),
        Holder::Shell
    );
    // A program's prompt under PowerShell, which shares its group.
    assert_eq!(prompter(plain, Some(10), 10, true, &shell), Holder::Unknown);
    // omp's, in a group of its own.
    assert_eq!(
        prompter(plain, Some(20), 10, true, &program),
        Holder::Group(20)
    );
    // A nested interactive shell's, alone in its own group.
    assert_eq!(prompter(plain, Some(20), 10, true, &shell), Holder::Shell);
    assert_eq!(prompter(plain, None, 10, false, &program), Holder::Unknown);
    // The leader's reading hears the click, as fish's does.
    assert_eq!(
        prompter(Click::Absolute, Some(20), 10, true, &fish),
        Holder::Shell
    );
    assert_eq!(
        prompter(plain, Some(20), 10, true, &fish),
        Holder::Group(20)
    );
    // Without a group, Windows' process tree decides.
    assert_eq!(prompter(plain, None, 10, true, &shell), Holder::Shell);
    assert_eq!(prompter(plain, None, 10, true, &program), Holder::Unknown);
}

#[test]
fn a_command_end_resets_only_after_a_c_where_the_session_s_shell_ends_it() {
    crate::testlog::init();
    let program = |_: Option<i32>, _: Click| false;
    let (at_prompt, running) = (|_: bool| (Some(10), true), |_: bool| (Some(10), false));
    let started = || Shell {
        started: true,
        ..Shell::default()
    };
    let end = |ours, group, shell: &mut Shell, own: &dyn Fn(bool) -> (Option<i32>, bool)| {
        ender(ours, Some(group), 10, shell, own, &program)
    };
    let c = |shell: &mut Shell| {
        let reads: Reads = (&|| Some(20), &program, &at_prompt);
        held(Mark::Output, b"133;C", 10, shell, reads)
    };
    // The shell's C, read once the command held the terminal, then its D, which resets once.
    let mut shell = started();
    assert_eq!(c(&mut shell), (Holder::Unknown, None));
    assert_eq!(end(true, 10, &mut shell, &at_prompt), (Holder::Shell, true));
    // A background job's D at the prompt ends no command.
    assert_eq!(
        end(false, 10, &mut shell, &at_prompt),
        (Holder::Shell, false)
    );
    // Over ssh, another group's D leaves the shell's command open.
    c(&mut shell);
    assert_eq!(
        end(true, 20, &mut shell, &at_prompt),
        (Holder::Group(20), false)
    );
    assert_eq!(end(true, 10, &mut shell, &at_prompt), (Holder::Shell, true));
    // `exec ssh`: the group's leader runs no shell now.
    c(&mut shell);
    assert_eq!(
        end(true, 10, &mut shell, &running),
        (Holder::Unknown, false)
    );
    let unknown = "pty 10: a D held by no known holder: group Some(10), ours true, named false, started true, own read Some((Some(10), false)) as (foreground, led)";
    assert!(crate::testlog::logged(unknown), "no `{unknown}`");
    // `-e ssh`: the session started no shell.
    let mut none = Shell::default();
    c(&mut none);
    assert_eq!(
        end(true, 10, &mut none, &at_prompt),
        (Holder::Unknown, false)
    );
    // A program's unnamed D under a shell that names its own.
    let mut named = Shell {
        named: true,
        ..started()
    };
    c(&mut named);
    assert_eq!(
        end(false, 10, &mut named, &at_prompt),
        (Holder::Unknown, false)
    );
}

/// A shell whose integration writes the token `ab12`.
fn tokened() -> Shell {
    Shell {
        started: true,
        named: true,
        token: Some(b"ab12".to_vec()),
        ..Shell::default()
    }
}

/// Reads `body` as a mark while `group` holds.
fn hear(body: &[u8], group: i32, shell: &mut Shell, nested: bool) -> (Holder, Option<bool>) {
    let mark = marks::read(&body[4..]).expect("a mark");
    let lone = move |_: Option<i32>, _: Click| nested;
    let reads: Reads = (&|| Some(group), &lone, &|_| (Some(group), true));
    held(mark, body, 10, shell, reads)
}

const C: &[u8] = b"133;C;aid=elyterminal;ely=ab12";
const D: &[u8] = b"133;D;0;aid=elyterminal;ely=ab12";

#[test]
fn the_shell_s_own_d_read_after_the_next_command_took_the_terminal_resets() {
    let mut shell = tokened();
    hear(C, 10, &mut shell, false);
    // The second command's group holds the terminal by now.
    assert_eq!(hear(D, 30, &mut shell, false), (Holder::Shell, Some(true)));
    hear(C, 30, &mut shell, false);
    assert_eq!(hear(D, 10, &mut shell, false), (Holder::Shell, Some(true)));
    // A prompt drawn again ends no command.
    assert_eq!(hear(D, 10, &mut shell, false), (Holder::Shell, Some(false)));
    // Another session's token, relayed over ssh, is another group's.
    hear(C, 10, &mut shell, false);
    let far = b"133;D;0;aid=elyterminal;ely=cd34";
    let group = (Holder::Group(20), Some(false));
    assert_eq!(hear(far, 20, &mut shell, false), group);
    assert_eq!(hear(D, 10, &mut shell, false), (Holder::Shell, Some(true)));
}

#[test]
fn another_session_s_d_read_after_ssh_left_is_not_the_shell_s() {
    let far = (
        &b"133;C;aid=elyterminal;ely=cd34"[..],
        &b"133;D;0;aid=elyterminal;ely=cd34"[..],
    );
    let stray = (Holder::Unknown, Some(false));
    // ssh left before the tap read its remote D.
    let mut shell = tokened();
    hear(C, 10, &mut shell, false);
    hear(far.0, 20, &mut shell, false);
    assert_eq!(hear(far.1, 10, &mut shell, false), stray);
    assert!(shell.ran && shell.open, "the stray D spent nothing");
    assert_eq!(hear(D, 10, &mut shell, false), (Holder::Shell, Some(true)));
    // A shell without a token takes no tokened D either.
    let mut fish = Shell {
        started: true,
        ..Shell::default()
    };
    hear(b"133;C", 10, &mut fish, false);
    hear(far.0, 20, &mut fish, false);
    assert_eq!(hear(far.1, 10, &mut fish, false), stray);
    let ends = (Holder::Shell, Some(true));
    assert_eq!(hear(b"133;D;0", 10, &mut fish, false), ends);
}

#[test]
fn each_nested_shell_ends_its_own_command_once() {
    // zsh runs fish 20, whose line runs fish 30.
    let mut shell = tokened();
    let ends = (Holder::Shell, Some(true));
    let none = (Holder::Shell, Some(false));
    hear(C, 10, &mut shell, false);
    hear(b"133;C", 20, &mut shell, true);
    hear(b"133;C", 30, &mut shell, true);
    assert_eq!(hear(b"133;D;0", 30, &mut shell, true), ends);
    // A background job's D at the inner prompt ends nothing.
    assert_eq!(hear(b"133;D;0", 30, &mut shell, true), none);
    assert_eq!(hear(b"133;D;0", 20, &mut shell, true), ends);
    assert_eq!(hear(b"133;D;0", 20, &mut shell, true), none);
    assert_eq!(hear(D, 10, &mut shell, false), ends);
    assert_eq!(hear(b"133;D;0", 20, &mut shell, true), none);
}

#[test]
fn a_nested_shell_s_d_leaves_the_session_s_own_command_open() {
    // zsh's line runs fish, whose command ends, then goes on.
    let mut shell = tokened();
    hear(C, 10, &mut shell, false);
    hear(b"133;C", 20, &mut shell, true);
    assert_eq!(
        hear(b"133;D;0", 20, &mut shell, true),
        (Holder::Shell, Some(true))
    );
    assert_eq!(hear(D, 10, &mut shell, false), (Holder::Shell, Some(true)));
    // An unnamed outer shell keeps its command too.
    let mut fish = Shell {
        started: true,
        ..Shell::default()
    };
    hear(b"133;C", 10, &mut fish, false);
    hear(b"133;C", 20, &mut fish, true);
    let ends = (Holder::Shell, Some(true));
    assert_eq!(hear(b"133;D;0", 20, &mut fish, true), ends);
    assert_eq!(hear(b"133;D;0", 10, &mut fish, false), ends);
    // A background job's D at either prompt ends nothing.
    let none = (Holder::Shell, Some(false));
    assert_eq!(hear(b"133;D;0", 10, &mut fish, false), none);
    assert_eq!(hear(b"133;D;0", 20, &mut fish, true), none);
}

#[test]
fn a_program_s_c_opens_no_command_for_a_shell_that_marks_no_start() {
    // macOS's bash 3.2 sends its D alone.
    let mut shell = tokened();
    assert_eq!(
        hear(b"133;C", 20, &mut shell, false),
        (Holder::Unknown, None)
    );
    assert_eq!(hear(D, 10, &mut shell, false), (Holder::Shell, Some(false)));
    // A program that names its C forges no token.
    hear(b"133;C;aid=elyterminal", 20, &mut shell, false);
    assert_eq!(hear(D, 10, &mut shell, false), (Holder::Shell, Some(false)));
}

#[test]
fn the_one_leaf_under_the_session_s_shell_is_the_nested_one() {
    let process = |pid: u32, of: u32, name: &str| (pid, of, name.to_string());
    // pwsh 10 runs nu 20; its console passes by.
    let idle = vec![
        process(10, 1, "pwsh.exe"),
        process(11, 10, "conhost.exe"),
        process(20, 10, "nu.exe"),
    ];
    let order = |pid: u32| Some(u64::from(pid));
    assert_eq!(leaves(&idle, 10, &order), [20]);
    let mut busy = idle.clone();
    busy.push(process(30, 20, "omp.exe"));
    assert_eq!(leaves(&busy, 10, &order), [30]);
    // An orphan whose parent's id passed on hangs under no one.
    let mut reused = busy.clone();
    reused.push(process(5, 30, "nu.exe"));
    assert_eq!(leaves(&reused, 10, &order), [30]);
    // An unreadable start tells nothing, so no shell.
    let hidden = |pid: u32| (pid != 30).then_some(u64::from(pid));
    assert!(leaves(&busy, 10, &hidden).is_empty());
    // A console whose start hides passes by.
    let quiet = |pid: u32| (pid != 11).then_some(u64::from(pid));
    assert_eq!(leaves(&idle, 10, &quiet), [20]);
    assert_eq!(leaves(&[process(10, 1, "pwsh.exe")], 10, &order), [10]);
}

/// A process tree the test started, ended with its children however the test leaves.
#[cfg(windows)]
struct Tree(std::process::Child);

#[cfg(windows)]
impl Drop for Tree {
    fn drop(&mut self) {
        let pid = self.0.id().to_string();
        let ended = std::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid])
            .output();
        let failed = match ended {
            Ok(out) if out.status.success() => None,
            Ok(out) => Some(format!(
                "{}: {}{}",
                out.status,
                String::from_utf8_lossy(&out.stdout).trim(),
                String::from_utf8_lossy(&out.stderr).trim()
            )),
            Err(error) => Some(format!("it did not run: {error}")),
        };
        // The outer shell goes by itself, so the wait cannot hang on it.
        if let Some(failed) = failed {
            eprintln!("taskkill for pwsh {pid} failed, {failed}; pwsh {pid} is killed alone");
            if let Err(error) = self.0.kill() {
                match self.0.try_wait() {
                    Ok(Some(_)) => {}
                    Ok(None) => {
                        return eprintln!(
                            "pwsh {pid} was not killed: {error}; pwsh {pid} is left running"
                        );
                    }
                    Err(waited) => {
                        return eprintln!(
                            "pwsh {pid} was not killed: {error}, nor read: {waited}; pwsh {pid} is left running"
                        );
                    }
                }
            }
        }
        if let Err(error) = self.0.wait() {
            eprintln!("pwsh {pid} was not waited for: {error}");
        }
    }
}

#[cfg(windows)]
#[test]
fn a_nested_interactive_powershell_is_the_one_leaf() {
    use crate::term::{procs, shell};
    use std::{
        io::{BufRead, BufReader, Write},
        path::Path,
        process::{Command, Stdio},
        sync::mpsc,
        time::Duration,
    };
    // The inner pwsh writes its own id once it runs, as `ask` or its command says; the outer passes the line on.
    let read = |inner: &str, ask: &[u8]| {
        let mut tree = Tree(
            Command::new("pwsh")
                .args(["-NoLogo", "-NoProfile", "-NoExit", "-Command", inner])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .expect("pwsh starts"),
        );
        let outer = tree.0.id();
        let input = tree.0.stdin.as_mut().expect("its input");
        input.write_all(ask).expect("the input takes the line");
        let output = tree.0.stdout.take().expect("its output");
        let (said, heard) = mpsc::channel();
        std::thread::spawn(move || {
            // An interactive pwsh echoes its prompt and the line it reads first.
            let ready = BufReader::new(output).lines().find(|line| {
                line.as_ref()
                    .map_or(true, |line| line.starts_with("ready "))
            });
            let _ = said.send(ready);
        });
        let line = heard
            .recv_timeout(Duration::from_secs(60))
            .unwrap_or_else(|error| panic!("the inner pwsh under {outer} said nothing: {error}"))
            .unwrap_or_else(|| panic!("the pwsh under {outer} ended without its id"))
            .expect("the outer pwsh's output reads");
        let ready: u32 = line["ready ".len()..]
            .trim()
            .parse()
            .unwrap_or_else(|error| panic!("the inner pwsh said {line:?}, not its id: {error}"));
        let (leaf, name) = leaf(outer).unwrap_or_else(|| panic!("no one leaf under {outer}"));
        assert_eq!(leaf, ready, "the leaf under {outer}");
        let (args, _) = procs::launch(ready).expect("the inner pwsh's arguments read");
        (nested(outer), name, args)
    };
    let said = "[Console]::Out.WriteLine(\"ready $PID\")";
    let (nested, ..) = read("pwsh -NoLogo -NoProfile", format!("{said}\n").as_bytes());
    assert!(nested);
    // The read proved first, a false from `nested` is the command's.
    let (nested, name, args) = read(
        &format!("pwsh -NoLogo -NoProfile -Command '{said}; Start-Sleep 30'"),
        b"",
    );
    assert!(
        args.iter().any(|arg| arg.contains("Start-Sleep")),
        "{args:?}"
    );
    let options = shell::options(Path::new(&name)).expect("pwsh's options");
    assert!(!options.interactive(&args[1..]), "{args:?}");
    assert!(!nested, "{args:?}");
}

#[cfg(unix)]
#[test]
fn an_option_s_value_is_no_operand() {
    use crate::term::shell::options;
    use std::path::Path;
    let read = |shell: &str, args: &[&str]| {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        options(Path::new(shell))
            .expect("a shell")
            .interactive(&args)
    };
    assert!(read(
        "/bin/bash",
        &["--rcfile", "/etc/ely", "-O", "extglob"]
    ));
    assert!(read("/usr/bin/zsh", &["-o", "vi"]));
    assert!(read("/opt/homebrew/bin/fish", &["-C", "set t 1"]));
    assert!(!read(
        "/opt/homebrew/bin/fish",
        &["-C", "set t 1", "a.fish"]
    ));
    assert!(!read("/bin/bash", &["-c", "true"]));
    assert!(!read("/bin/bash", &["--rcfile"]));
    assert!(read(
        "/opt/homebrew/bin/nu",
        &["--config", "c.nu", "-e", "ls"]
    ));
    assert!(!read("/opt/homebrew/bin/nu", &["a.nu"]));
    // Bundles, bash's optional values, command mode, the end of options.
    assert!(read("/bin/zsh", &["-lo", "vi"]));
    assert!(read("/bin/zsh", &["--emulate", "zsh"]));
    assert!(read("/bin/bash", &["-iO", "extglob"]));
    assert!(read("/bin/bash", &["+o"]));
    assert!(read("/opt/homebrew/bin/fish", &["-NC", "set t 1"]));
    assert!(!read(
        "/opt/homebrew/bin/fish",
        &["-C", "x", "--command=read"]
    ));
    assert!(!read("/opt/homebrew/bin/fish", &["-c'read'"]));
    assert!(!read("/bin/bash", &["--", "--rcfile"]));
    assert!(!read("/bin/zsh", &["--", "-o", "vi"]));
    assert!(read("/bin/bash", &["--"]));
    // Each bash value is the next argument; zsh's other stops; fish's prefixes.
    assert!(read("/bin/bash", &["-oi", "vi"]));
    assert!(read("/bin/bash", &["-oO", "vi", "extglob"]));
    for stop in [
        &["+", "-o", "vi"][..],
        &["+-", "-o", "vi"],
        &["-lb", "-o", "vi"],
        &["-i-", "-o", "vi"],
    ] {
        assert!(!read("/bin/zsh", stop), "{stop:?}");
    }
    assert!(read("/bin/zsh", &["-b"]));
    assert!(!read("/opt/homebrew/bin/fish", &["-C", "x", "--comm=read"]));
    assert!(!read("/opt/homebrew/bin/fish", &["--c=read"]));
    assert!(read("/opt/homebrew/bin/fish", &["--init-comm", "set t 1"]));
    assert!(!read("/opt/homebrew/bin/fish", &["--pr"]));
    // bash's single dash names; pwsh's prefixes; nu's bundles and lists.
    assert!(read("/bin/bash", &["-rcfile", "rc", "-norc"]));
    assert!(read("/bin/bash", &["-init-file", "rc"]));
    assert!(read(
        "/opt/homebrew/bin/pwsh",
        &["-nop", "-wo", "/tmp", "-outp", "Text"]
    ));
    assert!(!read("/opt/homebrew/bin/pwsh", &["-Comm", "Get-Date"]));
    assert!(read("/opt/homebrew/bin/nu", &["-ne", "print 1"]));
    assert!(read("/opt/homebrew/bin/nu", &["-nI", "/tmp"]));
    assert!(read(
        "/opt/homebrew/bin/nu",
        &["-n", "--log-include", "a", "b"]
    ));
    assert!(!read("/opt/homebrew/bin/nu", &["-nc", "ls"]));
    assert!(read("/opt/homebrew/bin/pwsh", &["-NoLogo", "-NoPro"]));
    assert!(read("/opt/homebrew/bin/pwsh", &["-NoProfile", "-in"]));
    assert!(read("/opt/homebrew/bin/pwsh", &["--NoLogo", "/NoProfile"]));
    assert!(read(
        "/opt/homebrew/bin/pwsh",
        &["\u{2013}NoLogo", " -NoProfile ", "\u{2014}\u{2014}NoExit"]
    ));
    assert!(read("/opt/homebrew/bin/pwsh", &["-ea", "x", "-NoExit"]));
    assert!(!read(
        "/opt/homebrew/bin/nu",
        &["-n", "--log-include=nu_cli", "a.nu"]
    ));
    assert!(read(
        "/opt/homebrew/bin/pwsh",
        &["-NoLogo", "-executionpolicy", "Bypass"]
    ));
    assert!(!read("/opt/homebrew/bin/pwsh", &["-Command", "Get-Date"]));
    assert!(options(Path::new("/bin/sleep")).is_none());
    assert!(crate::term::shell::relays(Path::new("/usr/bin/ssh")));
    assert!(!crate::term::shell::relays(Path::new("/bin/zsh")));
    let own = crate::term::unix::name(std::process::id() as i32).expect("its own name");
    assert!(own.to_string_lossy().starts_with("elyterminal"), "{own:?}");
}

#[cfg(unix)]
#[test]
fn a_shell_caught_in_its_exec_names_no_shell() {
    use std::{
        io::{BufRead, BufReader},
        os::unix::process::CommandExt,
        process::{Command, Stdio},
    };
    let shells = (0..200)
        .filter(|_| {
            let mut child = Command::new("sh")
                .args(["-c", "echo ready; exec /bin/cat"])
                .process_group(0)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .expect("it starts");
            let mut ready = String::new();
            let output = child.stdout.as_mut().expect("its output");
            BufReader::new(output)
                .read_line(&mut ready)
                .expect("it says");
            // Reads across the exec, so one may straddle it.
            let read = (0..50).any(|_| prompts(child.id() as i32, Click::Arrows, 0));
            // SAFETY: a signal to the test's own group.
            unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
            child.wait().expect("it ends");
            read
        })
        .count();
    assert_eq!(shells, 0, "cat read as a shell");
}

#[cfg(unix)]
#[test]
fn only_an_interactive_shell_leading_its_group_draws_its_prompt() {
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::process::CommandExt,
        process::{Command, Stdio},
    };
    // Each says `ready` once it runs, past Linux's exec.
    let read = |program: &str, args: &[&str], line: &[u8], click: Click| {
        let mut child = Command::new(program)
            .args(args)
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("it starts");
        child
            .stdin
            .as_mut()
            .expect("its input")
            .write_all(line)
            .expect("it reads");
        let mut ready = String::new();
        let output = child.stdout.as_mut().expect("its output");
        BufReader::new(output)
            .read_line(&mut ready)
            .expect("it says");
        assert_eq!(ready, "ready\n", "{program} {args:?}");
        let read = prompts(child.id() as i32, click, 0);
        // SAFETY: a signal to the test's own group.
        unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
        child.wait().expect("it ends");
        read
    };
    let (plain, click) = (Click::Arrows, Click::Absolute);
    assert!(read("bash", &["-s"], b"echo ready\n", plain));
    assert!(read("bash", &["+H", "-s"], b"echo ready\n", plain));
    assert!(read("zsh", &["-f", "-s"], b"echo ready\n", plain));
    // A command's or a script's operand.
    assert!(!read(
        "bash",
        &["-c", "echo ready; read -r line"],
        b"",
        plain
    ));
    assert!(!read("bash", &["-s", "operand"], b"echo ready\n", plain));
    // A job beside the shell, as a subshell runs one.
    assert!(!read("bash", &["-s"], b"sleep 30 & echo ready\n", plain));
    assert!(!read("bash", &["-s"], b"sleep 30 & echo ready\n", click));
    // A program alone in its group.
    assert!(!read(
        "sh",
        &["-c", "echo ready; exec sleep 30"],
        b"",
        plain
    ));
    // fish's clicks are its own line's, beside a job too.
    let job = ["--no-config", "--init-command=sleep 30 & echo ready"];
    assert!(read("fish", &job, b"", click));
    assert!(!read("fish", &job, b"", plain));
    // A fish command's `read`, as a script's, is the program's.
    let asks = ["--no-config", "-c", "echo ready; read line"];
    assert!(!read("fish", &asks, b"", click));
}
