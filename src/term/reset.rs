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
        let on = on(self.mouse, *self.pty.term.lock().mode());
        match on.is_empty() {
            true => log::info!("terminal {pid}: input modes reset asked; nothing on"),
            false => log::info!(
                "terminal {pid}: input modes reset asked; on: {}",
                on.join(", ")
            ),
        }
        wake.ask(pid);
        // A program gone silent inside a sequence is cancelled.
        cx.spawn(async move |view, cx| {
            while wake.pending() && view.upgrade().is_some() {
                cx.background_executor().timer(QUIET).await;
                wake.ring(pid);
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::term::mouse::{Format, Tracking};

    #[test]
    fn each_mode_a_reset_turns_off_is_named_while_on() {
        let shown = TermMode::SHOW_CURSOR;
        assert!(on(MouseMode::default(), shown).is_empty());
        let mouse = MouseMode {
            tracking: Tracking::Any,
            format: Format::X10,
        };
        assert_eq!(on(mouse, shown), ["mouse tracking"]);
        let focus = on(MouseMode::default(), shown | TermMode::FOCUS_IN_OUT);
        assert_eq!(focus.contains(&"focus reporting"), cfg!(not(windows)));
        let kitty = shown | TermMode::DISAMBIGUATE_ESC_CODES;
        assert_eq!(on(MouseMode::default(), kitty), ["kitty keyboard flags"]);
        let hidden = on(MouseMode::default(), TermMode::empty());
        assert_eq!(hidden, ["a hidden cursor"]);
    }
}
