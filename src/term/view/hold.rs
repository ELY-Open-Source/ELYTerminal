//! A pane `--noclose` keeps once its program ends: its output, then one line saying how it ended.

use std::process::ExitStatus;

use alacritty_terminal::{
    event::EventListener,
    grid::Dimensions,
    index::Line,
    term::Term,
    vte::ansi::{Attr, CharsetIndex, Handler, StandardCharset},
};
use ely_gpui_component::i18n::I18n;
use gpui::Context;

use super::TerminalView;

impl TerminalView {
    /// Keeps the pane after its program ended with `status`: the notice below the output, and nothing that reads the program.
    pub fn hold(&mut self, status: ExitStatus, cx: &mut Context<Self>) {
        let notice = notice(status, cx.global::<I18n>());
        write(&mut self.pty.term.lock(), &notice);
        self.kept = true;
        log::info!(
            "terminal {}: its program ended, {status}; held, as --noclose asked",
            self.pty.pid
        );
        cx.notify();
    }
}

/// How `status` ended, as the held pane's last line says.
fn notice(status: ExitStatus, words: &I18n) -> String {
    match (status.code(), signal(status)) {
        (Some(code), _) => words.text("et.hold.exited", &[("code", &code.to_string())]),
        (None, Some(signal)) => words.text("et.hold.signal", &[("signal", &signal.to_string())]),
        (None, None) => unreachable!("terminal: an ended program's {status} has no code"),
    }
    .to_string()
}

#[cfg(unix)]
fn signal(status: ExitStatus) -> Option<i32> {
    std::os::unix::process::ExitStatusExt::signal(&status)
}

#[cfg(windows)]
fn signal(_: ExitStatus) -> Option<i32> {
    None
}

/// `notice` on its own line below the cursor and the screen's last written row, in the default look, letters and no link.
fn write<T: EventListener>(term: &mut Term<T>, notice: &str) {
    term.terminal_attribute(Attr::Reset);
    term.set_hyperlink(None);
    term.configure_charset(CharsetIndex::G0, StandardCharset::Ascii);
    term.set_active_charset(CharsetIndex::G0);
    let cursor = term.grid().cursor.point.line.0;
    let written = (0..term.screen_lines() as i32)
        .rev()
        .find(|line| !term.grid()[Line(*line)].is_clear());
    let below = written.map_or(cursor, |line| line.max(cursor));
    // The whole screen scrolls, so a program's region neither bends nor bounds the line feed.
    term.set_scrolling_region(1, None);
    term.goto(below, 0);
    if !term.grid()[Line(below)].is_clear() {
        term.linefeed();
    }
    for character in notice.chars() {
        term.input(character);
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::{
        event::VoidListener,
        index::{Column, Line},
        term::{Config, cell::Cell, test::TermSize},
        vte::ansi::Processor,
    };

    use super::*;
    use crate::{i18n, settings::Language};

    fn row(term: &Term<VoidListener>, line: i32) -> String {
        let text: String = (0..30)
            .map(|column| term.grid()[Line(line)][Column(column)].c)
            .collect();
        text.trim_end().to_string()
    }

    #[cfg(unix)]
    fn ended(code: i32) -> ExitStatus {
        std::os::unix::process::ExitStatusExt::from_raw(code << 8)
    }

    #[cfg(windows)]
    fn ended(code: i32) -> ExitStatus {
        std::os::windows::process::ExitStatusExt::from_raw(code as u32)
    }

    #[test]
    fn the_notice_names_the_exit_code_in_the_shown_language() {
        let english = i18n::catalogs(Language::English);
        assert_eq!(notice(ended(3), &english), "Process exited with 3");
        let chinese = i18n::catalogs(Language::SimplifiedChinese);
        assert_eq!(notice(ended(0), &chinese), "进程以 0 退出");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_killed_by_a_signal_names_the_signal() {
        let killed = std::os::unix::process::ExitStatusExt::from_raw(9);
        let english = i18n::catalogs(Language::English);
        assert_eq!(notice(killed, &english), "Process killed by signal 9");
    }

    #[test]
    fn the_notice_goes_below_the_output_on_a_line_of_its_own() {
        let mut term = Term::new(Config::default(), &TermSize::new(30, 4), VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut term, b"MARK\r\n\x1b[31mhalf");
        write(&mut term, "Process exited with 3");
        assert_eq!(row(&term, 0), "MARK");
        assert_eq!(row(&term, 1), "half");
        assert_eq!(row(&term, 2), "Process exited with 3");
        let look = term.grid()[Line(2)][Column(0)].fg;
        assert_eq!(look, Cell::default().fg, "in the default look");

        let mut term = Term::new(Config::default(), &TermSize::new(30, 4), VoidListener);
        parser.advance(&mut term, b"MARK\r\n");
        write(&mut term, "Process exited with 0");
        assert_eq!(row(&term, 1), "Process exited with 0", "no blank line");

        let mut term = Term::new(Config::default(), &TermSize::new(30, 4), VoidListener);
        parser.advance(&mut term, b"MARK\r");
        write(&mut term, "Process exited with 0");
        assert_eq!(row(&term, 0), "MARK", "a carriage return keeps the line");
        assert_eq!(row(&term, 1), "Process exited with 0");
    }

    #[test]
    fn the_notice_goes_below_the_last_written_row_wherever_the_cursor_or_region_left_it() {
        let mut term = Term::new(Config::default(), &TermSize::new(30, 5), VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut term, b"MARK\r\nTAIL\x1b[1A");
        write(&mut term, "exited");
        assert_eq!(
            (row(&term, 0), row(&term, 1), row(&term, 2)),
            ("MARK".into(), "TAIL".into(), "exited".into())
        );

        let mut term = Term::new(Config::default(), &TermSize::new(30, 4), VoidListener);
        parser.advance(&mut term, b"\x1b[1;2r1\r\n2\r\n\x1b[4;1HLAST\x1b[1;1H");
        write(&mut term, "exited");
        assert_eq!(row(&term, 2), "LAST", "the whole screen scrolled up once");
        assert_eq!(row(&term, 3), "exited");
    }

    #[test]
    fn the_notice_reads_in_letters_and_carries_no_link_the_program_left() {
        let mut term = Term::new(Config::default(), &TermSize::new(30, 4), VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut term, b"\x1b(0\x1b]8;;https://example.com\x1b\\qqq\r\n");
        assert_eq!(row(&term, 0), "\u{2500}\u{2500}\u{2500}", "line drawing");
        write(&mut term, "exited");
        assert_eq!(row(&term, 1), "exited");
        let cell = &term.grid()[Line(1)][Column(0)];
        assert_eq!(cell.hyperlink(), None, "no link the program opened");
    }
}
