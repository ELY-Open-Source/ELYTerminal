use std::{collections::VecDeque, sync::Arc};

use alacritty_terminal::{
    event::VoidListener,
    index::{Column, Line},
    term::{Config, Term, TermMode, test::TermSize},
    tty::EventedReadWrite,
    vte::ansi::Processor,
};
use polling::{Event, PollMode, Poller};

use super::*;
use crate::term::tap::Tapped;

/// A pty reading `chunks`, one a read, each followed by an answer that it would block, as a nonblocking pty's.
struct Silent {
    chunks: VecDeque<Vec<u8>>,
    /// A chunk was read since the last block.
    read: bool,
    sink: io::Sink,
}

impl io::Read for Silent {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if std::mem::take(&mut self.read) {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let chunk = self.chunks.pop_front().ok_or(io::ErrorKind::WouldBlock)?;
        self.read = true;
        buf[..chunk.len()].copy_from_slice(&chunk);
        Ok(chunk.len())
    }
}

impl EventedReadWrite for Silent {
    type Reader = Self;
    type Writer = io::Sink;

    unsafe fn register(&mut self, _: &Arc<Poller>, _: Event, _: PollMode) -> io::Result<()> {
        Ok(())
    }

    fn reregister(&mut self, _: &Arc<Poller>, _: Event, _: PollMode) -> io::Result<()> {
        Ok(())
    }

    fn deregister(&mut self, _: &Arc<Poller>) -> io::Result<()> {
        Ok(())
    }

    fn reader(&mut self) -> &mut Self {
        self
    }

    fn writer(&mut self) -> &mut io::Sink {
        &mut self.sink
    }
}

fn pair(chunks: &[&[u8]]) -> (Tapped<Silent>, Arc<Wake>) {
    let (sender, _) = futures::channel::mpsc::unbounded();
    let pty = Silent {
        chunks: chunks.iter().map(|chunk| chunk.to_vec()).collect(),
        read: false,
        sink: io::sink(),
    };
    let wake = Arc::new(Wake::new().expect("a wake"));
    (Tapped::new(pty, sender, 1, wake.clone()), wake)
}

/// What one read gives the parser, none when the pty would block.
fn read(tapped: &mut Tapped<Silent>) -> Option<Vec<u8>> {
    let mut buf = vec![0; 1 << 16];
    let count = io::Read::read(tapped, &mut buf).ok()?;
    Some(buf[..count].to_vec())
}

#[test]
fn a_reset_leads_the_next_read_in_ground() {
    let (mut tapped, wake) = pair(&[b"$ ", b"x"]);
    assert_eq!(read(&mut tapped).as_deref(), Some(&b"$ "[..]));
    wake.ask(1);
    let led = read(&mut tapped).expect("the reset and the program's byte");
    assert_eq!(led, [RESET, b"x"].concat());
    assert_eq!(read(&mut tapped), None, "once");
}

#[test]
fn a_silent_program_s_reset_comes_alone() {
    let (mut tapped, wake) = pair(&[]);
    wake.ask(1);
    assert_eq!(read(&mut tapped).as_deref(), Some(RESET));
}

#[test]
fn a_reset_waits_out_a_sequence_and_a_split_character() {
    let (mut tapped, wake) = pair(&[b"\x1b]0;ti", b"tle\x07"]);
    read(&mut tapped).expect("an open title");
    wake.ask(1);
    let held = read(&mut tapped).expect("the title's end");
    assert!(
        !held.windows(RESET.len()).any(|run| run == RESET),
        "{held:?}"
    );
    assert_eq!(read(&mut tapped).as_deref(), Some(RESET), "in ground");
    let (mut split, wake) = pair(&[b"\xc3", b"\xa9"]);
    read(&mut split).expect("half a character");
    wake.ask(1);
    assert_eq!(
        read(&mut split).as_deref(),
        Some(&b"\xa9"[..]),
        "the character first"
    );
    assert_eq!(read(&mut split).as_deref(), Some(RESET));
}

#[test]
fn a_program_that_died_inside_a_sequence_keeps_the_reset_waiting() {
    let (mut tapped, wake) = pair(&[b"\x1b[31"]);
    read(&mut tapped).expect("half a CSI");
    wake.ask(1);
    assert_eq!(read(&mut tapped), None, "nothing cut into it");
    assert!(wake.pending.load(Ordering::Relaxed));
}

#[test]
fn a_character_split_across_reads_is_found() {
    assert!(mid_char(b"ab\xc3"));
    assert!(mid_char(b"\xe4\xb8"));
    assert!(!mid_char(b"\xe4\xb8\xad"));
    assert!(!mid_char(b"x\x1b["));
    assert!(!mid_char(b""));
}

#[test]
fn the_reset_turns_off_what_a_program_left_and_keeps_the_screen() {
    let config = Config {
        kitty_keyboard: true,
        ..Config::default()
    };
    let mut term = Term::new(config, &TermSize::new(20, 4), VoidListener);
    let mut parser: Processor = Processor::new();
    let left = b"history\r\n\x1b[?1003h\x1b[?1006h\x1b[?1004h\x1b[?25l\x1b[>1u\x1b[>3u\x1b[?2004h";
    parser.advance(&mut term, left);
    parser.advance(&mut term, RESET);
    let mode = *term.mode();
    assert!(!mode.intersects(TermMode::MOUSE_MODE | TermMode::SGR_MOUSE));
    assert_eq!(
        mode.contains(TermMode::FOCUS_IN_OUT),
        cfg!(windows),
        "ConPTY's own"
    );
    assert!(mode.contains(TermMode::SHOW_CURSOR));
    assert!(!mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL));
    assert!(mode.contains(TermMode::BRACKETED_PASTE), "the shell's own");
    parser.advance(&mut term, b"\x1b[<u");
    assert!(
        !term.mode().intersects(TermMode::KITTY_KEYBOARD_PROTOCOL),
        "a later pop finds none"
    );
    let first: String = (0..7)
        .map(|column| term.grid()[Line(0)][Column(column)].c)
        .collect();
    assert_eq!(first, "history");
}
