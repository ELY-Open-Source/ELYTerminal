use super::{Holder, marks::Click};

/// The process group that holds the terminal now, by `master`.
#[cfg(unix)]
pub(super) fn holder(master: Option<&(std::fs::File, bool)>, pid: u32) -> Option<i32> {
    use crate::term::unix;
    let (master, login) = master?;
    let group = match unix::foreground(master) {
        Ok(group) => group?,
        Err(error) => {
            log::warn!("pty {pid}: no foreground group for a report: {error}");
            return None;
        }
    };
    // The session's own shell counts as the pty's process, `login`'s child among them.
    match unix::own(pid as i32, *login, group) {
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
    let Some(options) = shell::options(&exe) else {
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
    if interactive && leader(group, pid).as_ref() != Some(&exe) {
        log::debug!("pty {pid}: group {group} left {exe:?} mid-read");
        return false;
    }
    // fish and nu mark their own lines and fork no copy.
    interactive
        && ((click != Click::Arrows && shell::clicks(&exe))
            || unix::lone(group).unwrap_or_else(|error| {
                log::warn!("pty {pid}: group {group}'s processes do not read: {error}");
                false
            }))
}

/// Whether an interactive shell, the one leaf under the session's or the session's own running nothing, drew it.
#[cfg(windows)]
pub(super) fn nested(pid: u32) -> bool {
    use crate::term::{procs, shell};
    let processes = match procs::processes() {
        Ok(processes) => processes,
        Err(error) => {
            log::warn!("pty {pid}: the processes do not read: {error}");
            return false;
        }
    };
    let [leaf] = leaves(&processes, pid, &procs::started)[..] else {
        return false;
    };
    let name = processes.iter().find(|(id, ..)| *id == leaf);
    let Some(options) = name.and_then(|(_, _, name)| shell::options(name.as_ref())) else {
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

/// A command end's holder: our named one's group, else as an unnamed prompt's; none where the session runs no shell.
pub(super) fn ender(
    (ours, shell): (bool, bool),
    group: Option<i32>,
    pid: u32,
    named: bool,
    prompts: &dyn Fn(Option<i32>, Click) -> bool,
) -> Holder {
    match group {
        Some(group) if ours && u32::try_from(group) != Ok(pid) => Holder::Group(group),
        Some(_) if !shell => Holder::Unknown,
        _ if ours => Holder::Shell,
        _ => prompter(Click::Arrows, group, pid, named, prompts),
    }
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
