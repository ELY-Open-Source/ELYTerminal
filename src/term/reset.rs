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

    /// Logs what the reset the parser met turned off, later where synchronized output still holds it.
    pub(super) fn modes_reset(&mut self, cx: &mut Context<Self>) {
        let pid = self.pty.pid;
        let Some(before) = self.pty.wake.before() else {
            return log::error!("terminal {pid}: a reset landed that no one asked for");
        };
        if !self.turned_off(before, false) {
            return;
        }
        log::debug!("terminal {pid}: the reset waits in the parser; read again later");
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(HELD).await;
            if view
                .update(cx, |view, _| view.turned_off(before, true))
                .is_err()
            {
                log::debug!("terminal {pid}: closed before its reset was logged");
            }
        })
        .detach();
    }

    /// Logs what went off since `before`; true, unlogged, while some stays on and `last` is not set.
    fn turned_off(&self, (mouse, mode): Before, last: bool) -> bool {
        let pid = self.pty.pid;
        let after = on(self.mouse, *self.pty.term.lock().mode());
        let (off, stays): (Vec<_>, Vec<_>) = on(mouse, mode)
            .into_iter()
            .partition(|what| !after.contains(what));
        if !last && !stays.is_empty() {
            return true;
        }
        match off.is_empty() {
            true => log::debug!("terminal {pid}: input modes reset; nothing went off"),
            false => log::info!(
                "terminal {pid}: input modes reset turned off {}",
                off.join(", ")
            ),
        }
        false
    }
}
