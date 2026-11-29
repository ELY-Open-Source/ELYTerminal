//! Reset input modes: what a program that died left on, the screen and history kept.

use alacritty_terminal::term::TermMode;
use gpui::Context;

use super::{mouse::MouseMode, tap::QUIET, view::TerminalView};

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

impl TerminalView {
    /// Asks the tap's next read in ground to turn off mouse tracking, focus reporting and the kitty flags, and to show the cursor.
    pub(super) fn reset_modes(&mut self, cx: &mut Context<Self>) {
        let (pid, wake) = (self.pty.pid, self.pty.wake.clone());
        wake.ask((self.mouse, *self.pty.term.lock().mode()), pid);
        // A program silent inside a sequence gets its reset once it stayed so.
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(QUIET * 2).await;
            wake.ring(pid);
        })
        .detach();
    }

    /// Logs what the reset the parser met turned off.
    pub(super) fn modes_reset(&mut self) {
        let pid = self.pty.pid;
        let Some((mouse, mode)) = self.pty.wake.before() else {
            return log::error!("terminal {pid}: a reset landed that no one asked for");
        };
        let after = on(self.mouse, *self.pty.term.lock().mode());
        let off: Vec<_> = on(mouse, mode)
            .into_iter()
            .filter(|what| !after.contains(what))
            .collect();
        match off.is_empty() {
            true => log::debug!("terminal {pid}: input modes reset; nothing was on"),
            false => log::info!(
                "terminal {pid}: input modes reset turned off {}",
                off.join(", ")
            ),
        }
    }
}
