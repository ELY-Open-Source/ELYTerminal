//! Reset input modes: what a program that died left on, the screen and history kept.

use gpui::Context;

use super::view::TerminalView;

impl TerminalView {
    /// Asks the tap's next read to turn off mouse tracking, focus reporting and the kitty flags, and to show the cursor, in the stream's order.
    pub(super) fn reset_modes(&mut self, cx: &mut Context<Self>) {
        self.pty.wake.ask(self.pty.pid);
        cx.notify();
    }
}
