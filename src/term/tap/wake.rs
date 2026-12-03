//! Reset input modes in the stream: the view asks and wakes the loop, and the tap's next read in ground carries the reset.

#[cfg(windows)]
use std::sync::Arc;
use std::{
    io,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
#[cfg(unix)]
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
};

use alacritty_terminal::{term::TermMode, tty::EventedReadWrite};
#[cfg(windows)]
use polling::Poller;

use super::Tapped;
use crate::term::{mouse::MouseMode, pty::PtyEvent};

/// What a program that died left on, turned off: mouse tracking and its formats, focus reporting off Windows, every kitty flag; and the cursor shown.
#[cfg(not(windows))]
pub(crate) const RESET: &[u8] =
    b"\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1004l\x1b[<65535u\x1b[?25h";
/// ConPTY asks for focus reports itself, at its start.
#[cfg(windows)]
pub(crate) const RESET: &[u8] =
    b"\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[<65535u\x1b[?25h";

/// Cancels a sequence a program died inside.
const CAN: u8 = 0x18;

/// How long past its last byte a program stays silent inside a sequence before the reset cancels it.
pub const QUIET: Duration = Duration::from_millis(300);

/// The modes as a reset was asked: the view's mouse mode and the parser's.
pub type Before = (MouseMode, TermMode);

/// A reset the view asked for, and how it wakes the pty's loop.
pub struct Wake {
    pending: AtomicBool,
    /// The modes as it was asked.
    asked: Mutex<Option<Before>>,
    /// A pipe registered beside the pty: a byte written makes the loop read.
    #[cfg(unix)]
    pipe: (UnixStream, UnixStream),
    #[cfg(windows)]
    poller: Mutex<Option<Arc<Poller>>>,
}

/// What the parser holds across reads that the tap's scanners do not: part of a UTF-8 character, or an escape's intermediates.
#[derive(Default)]
pub(crate) struct Edge {
    /// Continuation bytes the character still wants.
    wants: u8,
    escape: bool,
}

impl Edge {
    pub(super) fn feed(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            match byte {
                0x1b => (self.escape, self.wants) = (true, 0),
                // CAN and SUB end an escape, as in vte.
                0x18 | 0x1a => (self.escape, self.wants) = (false, 0),
                // C0 controls run inside an escape, as in vte.
                0x00..=0x1f => self.wants = 0,
                // vte passes DEL and high bytes by inside one.
                0x20..=0x2f | 0x7f | 0x80..=0xff if self.escape => {}
                0x20..=0x7f => (self.escape, self.wants) = (false, 0),
                0x80..=0xbf => self.wants = self.wants.saturating_sub(1),
                0xc0..=0xdf => (self.escape, self.wants) = (false, 1),
                0xe0..=0xef => (self.escape, self.wants) = (false, 2),
                _ => (self.escape, self.wants) = (false, 3),
            }
        }
    }

    fn ground(&self) -> bool {
        self.wants == 0 && !self.escape
    }
}

impl Wake {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            pending: AtomicBool::new(false),
            asked: Mutex::new(None),
            #[cfg(unix)]
            pipe: {
                let (ear, bell) = UnixStream::pair()?;
                ear.set_nonblocking(true)?;
                bell.set_nonblocking(true)?;
                (ear, bell)
            },
            #[cfg(windows)]
            poller: Mutex::new(None),
        })
    }

    /// Asks the tap's next read to carry the reset, keeping `before` to tell what changed, and makes the loop read now.
    pub fn ask(&self, before: Before, pid: u32) {
        *self.asked.lock().expect("the wake's ask") = Some(before);
        self.pending.store(true, Ordering::Relaxed);
        self.ring(pid);
    }

    /// The modes as the reset that landed was asked.
    pub fn before(&self) -> Option<Before> {
        *self.asked.lock().expect("the wake's ask")
    }

    /// Makes alacritty's loop read: a byte into the pipe on Unix, its pty token's packet on Windows.
    pub fn ring(&self, pid: u32) {
        #[cfg(unix)]
        // A full pipe wakes the loop already.
        if let Err(error) = (&self.pipe.1).write(&[0])
            && error.kind() != io::ErrorKind::WouldBlock
        {
            log::error!("pty {pid}: cannot wake the event loop: {error}");
        }
        #[cfg(windows)]
        {
            use polling::os::iocp::{CompletionPacket, PollerIocpExt};
            let poller = self.poller.lock().expect("the wake's poller").clone();
            let Some(poller) = poller else {
                log::error!("pty {pid}: woken before the event loop registered it");
                return;
            };
            let event = polling::Event::readable(alacritty_terminal::tty::PTY_READ_WRITE_TOKEN);
            if let Err(error) = poller.post(CompletionPacket::new(event)) {
                log::error!("pty {pid}: cannot wake the event loop: {error}");
            }
        }
    }

    #[cfg(windows)]
    pub(super) fn keep(&self, poller: Option<Arc<Poller>>) {
        *self.poller.lock().expect("the wake's poller") = poller;
    }

    /// The pipe the loop polls beside the pty.
    #[cfg(unix)]
    pub(super) fn ear(&self) -> &UnixStream {
        &self.pipe.0
    }

    /// Whether a reset asked for has yet to reach the stream.
    pub fn pending(&self) -> bool {
        self.pending.load(Ordering::Relaxed)
    }

    /// Writes the reset at `buf`'s start, after CAN when `cancel`; its length.
    fn write(&self, buf: &mut [u8], cancel: bool, pid: u32) -> usize {
        let lead = usize::from(cancel);
        if buf.len() <= lead + RESET.len() || !self.pending.swap(false, Ordering::Relaxed) {
            return 0;
        }
        buf[0] = CAN;
        buf[lead..lead + RESET.len()].copy_from_slice(RESET);
        let cancelled = if cancel {
            ", a sequence the silent program left cancelled"
        } else {
            ""
        };
        log::info!("pty {pid}: input modes reset in the stream{cancelled}");
        lead + RESET.len()
    }
}

impl<P: EventedReadWrite> Tapped<P> {
    fn ground(&self) -> bool {
        self.scanner.ground() && self.modes.ground() && self.prompts.ground() && self.edge.ground()
    }

    /// Fills `buf[..take]`: the reset leads the program's bytes when one is asked and the parser stands in ground, or comes alone after CAN once a program inside a sequence wrote nothing for `QUIET`.
    pub(super) fn fill_resetting(
        &mut self,
        buf: &mut [u8],
        take: usize,
    ) -> io::Result<(usize, bool)> {
        #[cfg(unix)]
        {
            // Every read drains the pipe, so a byte that came after its reset wakes the loop no more.
            let mut drained = [0; 64];
            while matches!((&self.wake.pipe.0).read(&mut drained), Ok(got) if got > 0) {}
        }
        // The parser met a reset the last read carried.
        if let Some(held) = self.landed.take()
            && self
                .events
                .unbounded_send(PtyEvent::ModesReset(held))
                .is_err()
        {
            log::debug!("pty {}: a reset after its session closed", self.pid);
        }
        // The reset leads, so the parser meets it now.
        let held = self.modes.held();
        let mut led = 0;
        if self.ground() {
            led = self.wake.write(&mut buf[..take], false, self.pid);
        }
        let filled = self.fill(&mut buf[led..take]);
        if matches!(filled, Ok((count, _)) if count > 0) {
            self.spoke = Instant::now();
        }
        let (count, dry) = match filled {
            Ok((count, dry)) if led + count > 0 => (led + count, dry),
            // The error comes again at the next read.
            Err(_) if led > 0 => (led, true),
            Ok(_) | Err(_) if self.wake.pending() && self.spoke.elapsed() >= QUIET => {
                led = self.wake.write(&mut buf[..take], true, self.pid);
                (led, true)
            }
            Ok(nothing) => nothing,
            Err(error) => return Err(error),
        };
        if led > 0 {
            self.landed = Some(held);
        }
        Ok((count, dry))
    }

    /// Follows what the parser holds after `passed`, and wakes the loop again when a reset landed, to report it, or waits for a stream now in ground.
    pub(super) fn settle(&mut self, passed: &[u8]) {
        self.edge.feed(passed);
        if self.landed.is_some() || (self.wake.pending() && self.ground()) {
            self.wake.ring(self.pid);
        }
    }
}

#[cfg(test)]
mod tests;
