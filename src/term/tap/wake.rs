//! Reset input modes in the stream: the view asks and wakes the loop, and the tap's next read carries the reset.

#[cfg(windows)]
use std::sync::{Arc, Mutex};
use std::{
    io,
    sync::atomic::{AtomicBool, Ordering},
};
#[cfg(unix)]
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
};

#[cfg(windows)]
use polling::Poller;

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

/// A reset the view asked for, and how it wakes the pty's loop.
pub struct Wake {
    pending: AtomicBool,
    /// A pipe registered beside the pty: a byte written makes the loop read.
    #[cfg(unix)]
    pipe: (UnixStream, UnixStream),
    #[cfg(windows)]
    poller: Mutex<Option<Arc<Poller>>>,
}

impl Wake {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            pending: AtomicBool::new(false),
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

    /// Asks the tap's next read to carry the reset, and makes the loop read now.
    pub fn ask(&self, pid: u32) {
        self.pending.store(true, Ordering::Relaxed);
        #[cfg(unix)]
        // A full pipe wakes the loop already.
        if let Err(error) = (&self.pipe.1).write(&[0])
            && error.kind() != io::ErrorKind::WouldBlock
        {
            log::error!("pty {pid}: cannot wake the event loop for a reset: {error}");
        }
        #[cfg(windows)]
        self.post(pid);
        log::info!("pty {pid}: input modes reset asked");
    }

    /// Wakes alacritty's loop to read, through its own pty token.
    #[cfg(windows)]
    pub(super) fn post(&self, pid: u32) {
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

    #[cfg(windows)]
    pub(super) fn keep(&self, poller: Option<Arc<Poller>>) {
        *self.poller.lock().expect("the wake's poller") = poller;
    }

    /// The pipe the loop polls beside the pty.
    #[cfg(unix)]
    pub(super) fn ear(&self) -> &UnixStream {
        &self.pipe.0
    }

    /// Writes the reset at `buf`'s start when one is asked and the parser stands in ground, or, with `silent`, wherever it stands; its length.
    pub(super) fn lead(&self, buf: &mut [u8], ground: bool, silent: bool, pid: u32) -> usize {
        #[cfg(unix)]
        if self.pending.load(Ordering::Relaxed) {
            let mut drained = [0; 64];
            while matches!((&self.pipe.0).read(&mut drained), Ok(got) if got > 0) {}
        }
        if !(ground || silent) || buf.len() <= RESET.len() {
            return 0;
        }
        if !self.pending.swap(false, Ordering::Relaxed) {
            return 0;
        }
        let lead = usize::from(!ground);
        buf[0] = CAN;
        buf[lead..lead + RESET.len()].copy_from_slice(RESET);
        log::info!(
            "pty {pid}: input modes reset in the stream{}",
            if ground { "" } else { ", a sequence cancelled" }
        );
        lead + RESET.len()
    }
}

#[cfg(test)]
mod tests;
