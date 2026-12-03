//! Reset input modes: what a program that died left on, the screen and history kept.

use std::time::Duration;

use alacritty_terminal::term::TermMode;
use gpui::Context;

use super::{
    mouse::MouseMode,
    tap::{Before, QUIET},
    view::TerminalView,
};

/// The modes a reset turns off that `mode` and `mouse` hold, by name.
fn on(mouse: MouseMode, mode: TermMode) -> Vec<&'static str> {
    [
        (mouse != MouseMode::default(), "mouse tracking"),
        (
            !cfg!(windows) && mode.contains(TermMode::FOCUS_IN_OUT),
            "focus reporting",
        ),
        (
            mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL),
            "kitty keyboard flags",
        ),
        (!mode.contains(TermMode::SHOW_CURSOR), "a hidden cursor"),
    ]
    .into_iter()
    .filter_map(|(on, what)| on.then_some(what))
    .collect()
}

/// Longer than vte holds synchronized output, 150 ms.
const HELD: Duration = Duration::from_millis(200);

/// A readback's line and whether anything went off; none while held.
fn readback(before: Before, after: Before, held: bool) -> Option<(String, bool)> {
    let after = on(after.0, after.1);
    let (off, stays): (Vec<_>, Vec<_>) = on(before.0, before.1)
        .into_iter()
        .partition(|what| !after.contains(what));
    if held && !stays.is_empty() {
        return None;
    }
    let mut line = match off.is_empty() {
        true => "input modes reset; nothing went off".to_string(),
        false => format!("input modes reset turned off {}", off.join(", ")),
    };
    if !stays.is_empty() {
        line += &format!("; on at the readback: {}", stays.join(", "));
    }
    Some((line, !off.is_empty()))
}

impl TerminalView {
    /// Asks the tap's next read in ground to turn off mouse tracking, focus reporting and the kitty flags, and to show the cursor.
    pub(super) fn reset_modes(&mut self, cx: &mut Context<Self>) {
        let (pid, wake) = (self.pty.pid, self.pty.wake.clone());
        wake.ask((self.mouse, *self.pty.term.lock().mode()), pid);
        // A program gone silent inside a sequence is cancelled once quiet.
        cx.spawn(async move |view, cx| {
            while wake.pending() && view.upgrade().is_some() {
                cx.background_executor().timer(QUIET).await;
                wake.ring(pid);
            }
        })
        .detach();
    }

    /// Logs what the reset turned off, read again only when `held`.
    pub(super) fn modes_reset(&mut self, held: bool, cx: &mut Context<Self>) {
        let pid = self.pty.pid;
        let Some(before) = self.pty.wake.before() else {
            return log::error!("terminal {pid}: a reset landed that no one asked for");
        };
        // Without a sync, a later change is the program's own.
        if self.turned_off(before, held) {
            return;
        }
        log::debug!("terminal {pid}: synchronized output holds the reset; read again later");
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(HELD).await;
            if view
                .update(cx, |view, _| view.turned_off(before, false))
                .is_err()
            {
                log::debug!("terminal {pid}: closed before its reset was logged");
            }
        })
        .detach();
    }

    /// Logs what went off since `before`; false while held.
    fn turned_off(&self, before: Before, held: bool) -> bool {
        let pid = self.pty.pid;
        let after = (self.mouse, *self.pty.term.lock().mode());
        let Some((line, off)) = readback(before, after, held) else {
            return false;
        };
        match off {
            true => log::info!("terminal {pid}: {line}"),
            false => log::debug!("terminal {pid}: {line}"),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::term::mouse::{Format, Tracking};

    #[test]
    fn a_mode_a_program_set_again_is_not_read_again_as_the_reset_s() {
        let mouse = |tracking| MouseMode {
            tracking,
            format: Format::X10,
        };
        let focus = TermMode::FOCUS_IN_OUT | TermMode::SHOW_CURSOR;
        let before = (mouse(Tracking::Any), focus);
        // The program set focus reporting again right after the reset.
        let again = (mouse(Tracking::Off), focus);
        let names = cfg!(not(windows));
        let (line, off) = readback(before, again, false).expect("one readback, no later one");
        assert!(off && line.contains("turned off mouse tracking"), "{line}");
        assert_eq!(line.contains("on at the readback: focus reporting"), names);
        // Only a reset synchronized output holds is read again.
        assert_eq!(readback(before, before, true), None);
        let ended = (mouse(Tracking::Off), TermMode::SHOW_CURSOR);
        let (line, off) = readback(before, ended, false).expect("the later readback");
        assert!(off && line.contains("mouse tracking"), "{line}");
        // Held, with nothing left on, it is logged at once.
        assert!(readback(before, ended, true).is_some());
    }
}
