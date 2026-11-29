//! Reset input modes: what a program that died left on, the screen and history kept.

use std::sync::atomic::Ordering;

use alacritty_terminal::{
    event::EventListener,
    term::{Term, TermMode},
    vte::ansi::{Handler, NamedPrivateMode, PrivateMode},
};
use gpui::Context;

use super::view::TerminalView;

/// The mouse modes the parser holds, by their numbers.
const MOUSE: [(TermMode, NamedPrivateMode); 5] = [
    (
        TermMode::MOUSE_REPORT_CLICK,
        NamedPrivateMode::ReportMouseClicks,
    ),
    (
        TermMode::MOUSE_DRAG,
        NamedPrivateMode::ReportCellMouseMotion,
    ),
    (
        TermMode::MOUSE_MOTION,
        NamedPrivateMode::ReportAllMouseMotion,
    ),
    (TermMode::UTF8_MOUSE, NamedPrivateMode::Utf8Mouse),
    (TermMode::SGR_MOUSE, NamedPrivateMode::SgrMouse),
];

/// What a reset turned off: focus reporting, the kitty flags, and whether the cursor was hidden.
struct Left {
    focus: bool,
    kitty: TermMode,
    hidden: bool,
}

/// Turns off the parser's mouse modes, focus reporting and the shown screen's kitty flags, and shows the cursor.
fn reset<T: EventListener>(term: &mut Term<T>) -> Left {
    let was = *term.mode();
    for (mode, named) in MOUSE {
        if was.contains(mode) {
            term.unset_private_mode(PrivateMode::Named(named));
        }
    }
    let left = Left {
        // ConPTY asks for focus reports itself, at its start.
        focus: !cfg!(windows) && was.contains(TermMode::FOCUS_IN_OUT),
        kitty: was & TermMode::KITTY_KEYBOARD_PROTOCOL,
        hidden: !was.contains(TermMode::SHOW_CURSOR),
    };
    if left.focus {
        term.unset_private_mode(PrivateMode::Named(NamedPrivateMode::ReportFocusInOut));
    }
    if left.hidden {
        term.set_private_mode(PrivateMode::Named(NamedPrivateMode::ShowCursor));
    }
    term.pop_keyboard_modes(u16::MAX);
    left
}

impl TerminalView {
    /// Turns off mouse tracking, focus reporting and the kitty keyboard flags, and shows the cursor.
    pub(super) fn reset_modes(&mut self, cx: &mut Context<Self>) {
        let left = reset(&mut self.pty.term.lock());
        self.kitty = TermMode::empty();
        // The tap holds the mouse mode too, dropped before it scans its next read; modes it read before go unheard.
        self.pty.reset.fetch_add(1, Ordering::Relaxed);
        let mouse = std::mem::take(&mut self.mouse);
        log::info!(
            "terminal {}: input modes reset: mouse {mouse:?}, focus reporting {}, kitty {:?}, hidden cursor {}",
            self.pty.pid,
            left.focus,
            left.kitty,
            left.hidden
        );
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::{
        event::VoidListener,
        term::{Config, test::TermSize},
        vte::ansi::Processor,
    };

    use super::*;

    fn term(bytes: &[u8]) -> Term<VoidListener> {
        let config = Config {
            kitty_keyboard: true,
            ..Config::default()
        };
        let mut term = Term::new(config, &TermSize::new(20, 4), VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut term, bytes);
        term
    }

    #[test]
    fn a_reset_turns_off_what_a_program_left_and_keeps_the_screen() {
        let mut term = term(
            b"history\r\n\x1b[?1003h\x1b[?1006h\x1b[?1004h\x1b[?25l\x1b[>1u\x1b[>3u\x1b[?2004htext",
        );
        let left = reset(&mut term);
        assert_eq!(left.focus, !cfg!(windows), "ConPTY's own");
        assert!(left.hidden);
        assert!(
            !term
                .mode()
                .intersects(TermMode::MOUSE_MODE | TermMode::SGR_MOUSE)
        );
        assert!(left.kitty.contains(TermMode::DISAMBIGUATE_ESC_CODES));
        let mode = *term.mode();
        assert_eq!(mode.contains(TermMode::FOCUS_IN_OUT), cfg!(windows));
        assert!(mode.contains(TermMode::SHOW_CURSOR));
        assert!(!mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL));
        assert!(mode.contains(TermMode::BRACKETED_PASTE), "the shell's own");
        let mut parser: Processor = Processor::new();
        parser.advance(&mut term, b"\x1b[<u");
        assert!(
            !term.mode().intersects(TermMode::KITTY_KEYBOARD_PROTOCOL),
            "a later pop finds no flags"
        );
        let first: String = (0..7)
            .map(|column| {
                let line = alacritty_terminal::index::Line(0);
                term.grid()[line][alacritty_terminal::index::Column(column)].c
            })
            .collect();
        assert_eq!(first, "history");
    }

    #[test]
    fn a_clean_terminal_resets_nothing() {
        let left = reset(&mut term(b"text"));
        assert!(!left.focus && !left.hidden && left.kitty.is_empty());
    }
}
