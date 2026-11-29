//! Reset input modes: what a program that died left on, the screen and history kept.

use alacritty_terminal::term::TermMode;
use gpui::Context;

use super::{mouse::MouseMode, view::TerminalView};

impl TerminalView {
    /// Asks the tap's next read in ground to turn off mouse tracking, focus reporting and the kitty flags, and to show the cursor; logs what is on.
    pub(super) fn reset_modes(&mut self, cx: &mut Context<Self>) {
        let mode = *self.pty.term.lock().mode();
        let on = [
            (self.mouse != MouseMode::default(), "mouse tracking"),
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
        .collect::<Vec<_>>();
        let pid = self.pty.pid;
        if on.is_empty() {
            log::debug!("terminal {pid}: Reset input modes finds nothing on");
        } else {
            log::info!(
                "terminal {pid}: Reset input modes turns off {}",
                on.join(", ")
            );
        }
        self.pty.wake.ask(pid);
        cx.notify();
    }
}
