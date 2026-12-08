use super::{
    Holder,
    marks::{self, Click, Mark},
};

/// The foreground's holder, whether a group's interactive shell drew a mark, and whether the session's own did with the foreground it read.
pub(super) type Reads<'a> = (
    &'a dyn Fn() -> Option<i32>,
    &'a dyn Fn(Option<i32>, Click) -> bool,
    &'a dyn Fn(bool) -> (Option<i32>, bool),
);

/// A mark's holder, and for a D whether it ends the shell's command.
pub(super) fn held(
    mark: Mark,
    body: &[u8],
    pid: u32,
    shell: &mut Shell,
    (holder, prompts, own): Reads,
) -> (Holder, Option<bool>) {
    let body = body.strip_prefix(b"133;").unwrap_or_default();
    match mark {
        Mark::Prompt(_) if marks::named(body) => {
            // A nested shell's name stays its own.
            shell.named |= holder().is_some_and(|group| u32::try_from(group) == Ok(pid));
            (Holder::Shell, None)
        }
        Mark::Prompt(click) => (prompter(click, holder(), pid, shell.named, prompts), None),
        // The token names the shell's own C, whoever holds.
        Mark::Output if shell.owns(body) => {
            shell.open = true;
            (Holder::Unknown, None)
        }
        // An unnamed shell's command may hold already: any C counts.
        Mark::Output => {
            shell.ran = true;
            shell.spent.clear();
            shell.open |= shell.token.is_none();
            (Holder::Unknown, None)
        }
        // The shell's own D ends its own C alone.
        Mark::Done(_) if shell.owns(body) => {
            shell.ran = false;
            (Holder::Shell, Some(std::mem::take(&mut shell.open)))
        }
        // Another session's token is never this shell's.
        Mark::Done(_) if marks::token(body).is_some() => {
            let holder = match holder() {
                Some(group) if u32::try_from(group) != Ok(pid) => Holder::Group(group),
                _ => Holder::Unknown,
            };
            log::debug!("pty {pid}: a D of another session's token, held by {holder:?}");
            (holder, Some(false))
        }
        Mark::Done(_) => {
            let ours = marks::ours(body);
            let (holder, ends) = ender(ours, holder(), pid, shell, own, prompts);
            (holder, Some(ends))
        }
        Mark::Input => (Holder::Unknown, None),
    }
}

/// The process group that holds the terminal now, by `master`, as the kernel names it.
#[cfg(unix)]
pub(super) fn foreground(master: Option<&(std::fs::File, bool)>, pid: u32) -> Option<i32> {
    match crate::term::unix::foreground(&master?.0) {
        Ok(group) => group,
        Err(error) => {
            log::warn!("pty {pid}: no foreground group for a report: {error}");
            None
        }
    }
}

/// The process group that holds the terminal now, by `master`.
#[cfg(unix)]
pub(super) fn holder(master: Option<&(std::fs::File, bool)>, pid: u32) -> Option<i32> {
    use crate::term::unix;
    let group = foreground(master, pid)?;
    let login = master?.1;
    // The session's own shell counts as the pty's process, `login`'s child among them.
    match unix::own(pid as i32, login, group) {
        Ok(true) => Some(pid as i32),
        Ok(false) => Some(group),
        Err(error) => {
            log::warn!("pty {pid}: group {group}'s parent does not read: {error}");
            Some(group)
        }
    }
}

/// What `group`'s leader runs, or its name where that hides.
#[cfg(unix)]
fn leader(group: i32, pid: u32) -> Option<std::path::PathBuf> {
    use crate::term::unix;
    match unix::path(group) {
        Ok(exe) => Some(exe),
        // Another user's executable hides, its name does not.
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            match unix::name(group) {
                Ok(name) => Some(name),
                Err(error) => {
                    log::debug!("pty {pid}: group {group}'s leader has no name: {error}");
                    None
                }
            }
        }
        Err(error) => {
            log::debug!("pty {pid}: group {group}'s leader is gone: {error}");
            None
        }
    }
}

/// Whether an interactive shell leading `group` drew it.
#[cfg(unix)]
pub(super) fn prompts(group: i32, click: Click, pid: u32) -> bool {
    use crate::term::{shell, unix};
    let Some(exe) = leader(group, pid) else {
        return false;
    };
    // A relay's own pty shows its foreground, sudo's among them.
    if shell::relays(&exe) {
        return match unix::inner(group) {
            Ok(Some(inner)) if inner != group => prompts(inner, click, pid),
            Ok(_) => false,
            Err(error) => {
                log::debug!("pty {pid}: relay {group}'s pty does not read: {error}");
                false
            }
        };
    }
    // fish and nu mark their own lines and fork no copy.
    interactive(group, &exe, pid)
        && ((click != Click::Arrows && shell::clicks(&exe))
            || unix::lone(group).unwrap_or_else(|error| {
                log::warn!("pty {pid}: group {group}'s processes do not read: {error}");
                false
            }))
}

/// Whether an interactive shell leads `group`, as the session's own does at its prompt.
#[cfg(unix)]
pub(super) fn leads(group: i32, pid: u32) -> bool {
    leader(group, pid).is_some_and(|exe| interactive(group, &exe, pid))
}

/// Whether `group`'s leader, running `exe`, is a shell started interactive.
#[cfg(unix)]
fn interactive(group: i32, exe: &std::path::Path, pid: u32) -> bool {
    use crate::term::{shell, unix};
    let Some(options) = shell::options(exe) else {
        return false;
    };
    let interactive = match unix::args(group) {
        // Linux shows no arguments while an exec loads.
        Ok(args) if args.first().is_none_or(String::is_empty) => false,
        // An operand names a script or `-c`'s command.
        Ok(args) => options.interactive(&args[1..]),
        // macOS refuses our own process mid-exec: no shell yet.
        Err(error) if unix::owner(group).is_ok_and(|uid| uid == unsafe { libc::getuid() }) => {
            log::debug!("pty {pid}: group {group} is ours and mid-exec: {error}");
            false
        }
        Err(error) => {
            log::debug!("pty {pid}: group {group}'s arguments hide, taken as options: {error}");
            true
        }
    };
    // An exec between the two reads mixes two programs.
    if interactive && leader(group, pid).as_deref() != Some(exe) {
        log::debug!("pty {pid}: group {group} left {exe:?} mid-read");
        return false;
    }
    interactive
}

/// The one process under the session's shell that starts none, and its name.
#[cfg(windows)]
fn leaf(pid: u32) -> Option<(u32, String)> {
    use crate::term::procs;
    let processes = match procs::processes() {
        Ok(processes) => processes,
        Err(error) => {
            log::warn!("pty {pid}: the processes do not read: {error}");
            return None;
        }
    };
    let [leaf] = leaves(&processes, pid, &procs::started)[..] else {
        return None;
    };
    let (_, _, name) = processes.into_iter().find(|(id, ..)| *id == leaf)?;
    Some((leaf, name))
}

/// Whether the session's own shell runs nothing.
#[cfg(windows)]
pub(super) fn idle(pid: u32) -> bool {
    leaf(pid).is_some_and(|(leaf, _)| leaf == pid)
}

/// Whether an interactive shell, the one leaf under the session's, the session's own among them, drew it.
#[cfg(windows)]
pub(super) fn nested(pid: u32) -> bool {
    use crate::term::{procs, shell};
    let Some((leaf, name)) = leaf(pid) else {
        return false;
    };
    let Some(options) = shell::options(name.as_ref()) else {
        return false;
    };
    match procs::launch(leaf) {
        Ok((args, _)) if !args.is_empty() => options.interactive(&args[1..]),
        Ok(_) => false,
        Err(error) => {
            log::debug!("pty {pid}: process {leaf}'s arguments do not read: {error}");
            false
        }
    }
}

/// The processes under `root` that start none, consoles aside.
#[cfg(any(windows, test))]
pub(super) fn leaves(
    processes: &[(u32, u32, String)],
    root: u32,
    started: &dyn Fn(u32) -> Option<u64>,
) -> Vec<u32> {
    let console = |name: &str| {
        name.eq_ignore_ascii_case("conhost.exe") || name.eq_ignore_ascii_case("OpenConsole.exe")
    };
    let (mut under, mut at) = (vec![root], 0);
    while let Some(&pid) = under.get(at) {
        at += 1;
        // A dead parent's id passes on; a child starts after its parent.
        let born = started(pid);
        for (child, _, name) in processes.iter().filter(|(_, of, _)| *of == pid) {
            if console(name) {
                continue;
            }
            let Some((parent, start)) = born.zip(started(*child)) else {
                // An unknown start leaves the tree unknown.
                return Vec::new();
            };
            let after = start >= parent;
            if after && !under.contains(child) {
                under.push(*child);
            }
        }
    }
    let starts = |pid: u32| {
        processes.iter().any(|(child, of, name)| {
            *of == pid && *child != pid && under.contains(child) && !console(name)
        })
    };
    under.iter().copied().filter(|pid| !starts(*pid)).collect()
}

/// What the tap knows of the session's shell.
#[derive(Default)]
pub(super) struct Shell {
    /// It names its prompts.
    pub named: bool,
    /// The session started one, its program read at the start.
    pub started: bool,
    /// A C came since the session's shell's D.
    pub ran: bool,
    /// Groups whose D came since the last C.
    pub spent: Vec<i32>,
    /// The session's shell's command is open.
    pub open: bool,
    /// What the shell's integration writes on its marks.
    pub token: Option<Vec<u8>>,
}

impl Shell {
    /// Whether a mark's body carries the session's token.
    fn owns(&self, body: &[u8]) -> bool {
        self.token
            .as_deref()
            .is_some_and(|token| marks::token(body) == Some(token))
    }
}

/// A D's holder, the session's own read by `own` with whether it is ours, and whether it ends a command a C started.
fn ender(
    ours: bool,
    group: Option<i32>,
    pid: u32,
    shell: &mut Shell,
    own: &dyn Fn(bool) -> (Option<i32>, bool),
    prompts: &dyn Fn(Option<i32>, Click) -> bool,
) -> (Holder, bool) {
    let mut saw = None;
    let (holder, nested) = match group {
        Some(group) if u32::try_from(group) != Ok(pid) && ours => (Holder::Group(group), true),
        Some(group) if u32::try_from(group) != Ok(pid) => (
            prompter(Click::Arrows, Some(group), pid, shell.named, prompts),
            true,
        ),
        // A program's under a shell that names its own, as PowerShell's group holds both.
        _ if !ours && shell.named => (Holder::Unknown, false),
        _ if shell.started && saw.insert(own(ours)).1 => (Holder::Shell, false),
        _ => (Holder::Unknown, false),
    };
    if holder == Holder::Unknown {
        log::debug!(
            "pty {pid}: a D held by no known holder: group {group:?}, ours {ours}, named {}, started {}, own read {saw:?} as (foreground, led)",
            shell.named,
            shell.started
        );
    }
    if holder != Holder::Shell {
        return (holder, false);
    }
    // Each nested shell ends its own command once.
    if nested || shell.token.is_some() {
        let level = group.filter(|_| nested).unwrap_or(pid as i32);
        let ends = shell.ran && !shell.spent.contains(&level);
        if ends {
            shell.spent.push(level);
        }
        return (holder, ends);
    }
    // A D at a prompt, a background job's, ends no command.
    shell.ran = false;
    (holder, std::mem::take(&mut shell.open))
}

/// An unnamed prompt's holder, by its click and `group`, or none.
pub(super) fn prompter(
    click: Click,
    group: Option<i32>,
    pid: u32,
    named: bool,
    prompts: &dyn Fn(Option<i32>, Click) -> bool,
) -> Holder {
    let ours = |group: i32| u32::try_from(group) == Ok(pid);
    match group {
        Some(group) if !ours(group) && prompts(Some(group), click) => Holder::Shell,
        Some(group) if !ours(group) => Holder::Group(group),
        Some(_) if !named => Holder::Shell,
        None if prompts(None, click) => Holder::Shell,
        _ => Holder::Unknown,
    }
}

#[cfg(test)]
mod tests;
