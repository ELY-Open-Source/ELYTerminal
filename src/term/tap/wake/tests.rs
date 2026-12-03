use std::{collections::VecDeque, sync::Arc};

use alacritty_terminal::{
    event::VoidListener,
    index::{Column, Line},
    term::{Config, Term, test::TermSize},
    tty::EventedReadWrite,
    vte::ansi::Processor,
};
use polling::{Event, PollMode, Poller};

use super::*;
use crate::term::{
    mouse::{Format, Tracking},
    tap::Tapped,
};

/// Modes as nothing left them.
const BEFORE: Before = (
    MouseMode {
        tracking: Tracking::Off,
        format: Format::X10,
    },
    TermMode::empty(),
);

/// A pty reading `chunks`, one a read, each followed by an answer that it would block, as a nonblocking pty's.
struct Silent {
    chunks: VecDeque<Vec<u8>>,
    /// Its next read is interrupted.
    interrupt: bool,
    /// A chunk was read since the last block.
    read: bool,
    sink: io::Sink,
}

impl io::Read for Silent {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if std::mem::take(&mut self.interrupt) {
            return Err(io::ErrorKind::Interrupted.into());
        }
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
        interrupt: false,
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
    wake.ask(BEFORE, 1);
    let led = read(&mut tapped).expect("the reset and the program's byte");
    assert_eq!(led, [RESET, b"x"].concat());
    assert_eq!(read(&mut tapped), None, "once");
}

#[test]
fn a_reset_knows_whether_synchronized_output_holds_it() {
    let (mut tapped, wake) = pair(&[b"\x1b[?2026h", b"\x1b[?2026l"]);
    read(&mut tapped).expect("the sync's start");
    wake.ask(BEFORE, 1);
    read(&mut tapped).expect("the reset and the sync's end");
    assert_eq!(tapped.landed, Some(true), "the reset led the end");
    read(&mut tapped);
    wake.ask(BEFORE, 1);
    read(&mut tapped).expect("the reset");
    assert_eq!(tapped.landed, Some(false), "the sync ended");
    // vte ends a sync no one ended, after 150 ms.
    let (mut tapped, wake) = pair(&[b"\x1b[?2026h"]);
    read(&mut tapped).expect("the sync's start");
    std::thread::sleep(QUIET);
    wake.ask(BEFORE, 1);
    read(&mut tapped).expect("the reset");
    assert_eq!(tapped.landed, Some(false));
}

#[test]
fn a_silent_program_s_reset_comes_alone() {
    let (mut tapped, wake) = pair(&[]);
    wake.ask(BEFORE, 1);
    assert_eq!(read(&mut tapped).as_deref(), Some(RESET));
}

#[test]
fn a_reset_waits_out_a_sequence_and_split_characters() {
    let (mut tapped, wake) = pair(&[b"\x1b]0;ti", b"tle\x07"]);
    read(&mut tapped).expect("an open title");
    wake.ask(BEFORE, 1);
    let held = read(&mut tapped).expect("the title's end");
    assert!(
        !held.windows(RESET.len()).any(|run| run == RESET),
        "{held:?}"
    );
    assert_eq!(read(&mut tapped).as_deref(), Some(RESET), "in ground");
    for chunks in [
        &[&b"\xe4"[..], b"\xb8", b"\xad"][..],
        &[&b"\x1b("[..], b"0q"][..],
        // vte skips DEL and high bytes inside an escape.
        &[&b"\x1b(\x7f"[..], b"0q"][..],
        &[&b"\x1b(\xc3"[..], b"0q"][..],
    ] {
        let (mut split, wake) = pair(chunks);
        read(&mut split).expect("the first part");
        wake.ask(BEFORE, 1);
        for part in &chunks[1..] {
            assert_eq!(read(&mut split).as_deref(), Some(*part), "{chunks:?}");
        }
        assert_eq!(read(&mut split).as_deref(), Some(RESET), "{chunks:?}");
    }
}

#[test]
fn a_program_silent_inside_a_sequence_gets_it_cancelled_past_the_quiet() {
    let (mut tapped, wake) = pair(&[b"\x1b[31"]);
    read(&mut tapped).expect("half a CSI");
    wake.ask(BEFORE, 1);
    assert_eq!(read(&mut tapped), None, "nothing cut into it yet");
    std::thread::sleep(QUIET);
    let cancelled = read(&mut tapped).expect("a cancel and the reset");
    assert_eq!(cancelled, [&[CAN][..], RESET].concat());
}

#[test]
fn a_program_writing_in_pieces_past_the_ask_s_quiet_is_not_cancelled() {
    let (mut tapped, wake) = pair(&[b"\x1b]0;a", b"b"]);
    read(&mut tapped).expect("an open title");
    wake.ask(BEFORE, 1);
    std::thread::sleep(QUIET / 2);
    assert_eq!(read(&mut tapped).as_deref(), Some(&b"b"[..]));
    // Past the ask's quiet, within the last byte's.
    std::thread::sleep(QUIET * 5 / 8);
    assert_eq!(read(&mut tapped), None, "the title goes on");
    assert!(wake.pending());
    std::thread::sleep(QUIET / 2);
    let cancelled = read(&mut tapped).expect("a cancel and the reset");
    assert_eq!(cancelled, [&[CAN][..], RESET].concat());
    assert!(!wake.pending());
}

#[test]
fn a_cancel_inside_an_escape_ends_it_for_the_reset() {
    let (mut tapped, wake) = pair(&[b"\x1b(\x18"]);
    read(&mut tapped).expect("a cancelled escape");
    wake.ask(BEFORE, 1);
    assert_eq!(read(&mut tapped).as_deref(), Some(RESET));
}

#[test]
fn an_interrupted_read_keeps_the_reset_it_led() {
    let (mut tapped, wake) = pair(&[]);
    tapped.inner.interrupt = true;
    wake.ask(BEFORE, 1);
    assert_eq!(read(&mut tapped).as_deref(), Some(RESET));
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
