//! The private modes the tap follows before the parser.

use std::sync::atomic::{AtomicU64, Ordering};

use futures::channel::mpsc::UnboundedSender;

use super::PARAMS;
use crate::term::{mouse::MouseMode, pty::PtyEvent};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Csi {
    #[default]
    Ground,
    Escape,
    Bracket,
    Private,
}

/// The mouse modes as xterm holds them, read as vte reads; alacritty drops 9. On Windows, win32-input-mode too.
#[derive(Default)]
pub(crate) struct Modes {
    state: Csi,
    params: Vec<u32>,
    /// Values begun, subparameters too.
    fields: usize,
    /// Past a `:`, whose subparameters the parser's mode sets skip.
    sub: bool,
    pub(super) mode: MouseMode,
    /// The view's count of resets as the mode was last dropped.
    resets: u64,
    /// Keys go as Windows' records, as ConPTY asks; a full reset ends it, as in Windows Terminal.
    #[cfg(windows)]
    pub(super) win32: bool,
}

impl Modes {
    /// Scans `read`, the mouse mode dropped first when the view reset it, and reports each change.
    pub(super) fn scan(
        &mut self,
        read: &[u8],
        reset: &AtomicU64,
        events: &UnboundedSender<PtyEvent>,
        pid: u32,
    ) {
        let resets = reset.load(Ordering::Relaxed);
        if resets != self.resets {
            (self.mode, self.resets) = (MouseMode::default(), resets);
        }
        #[cfg(windows)]
        let win32 = self.win32;
        if let Some(mode) = self.feed(read) {
            log::info!("pty {pid}: mouse {mode:?}");
            if events
                .unbounded_send(PtyEvent::Mouse(mode, resets))
                .is_err()
            {
                log::debug!("pty {pid}: a mouse mode after its session closed");
            }
        }
        #[cfg(windows)]
        if self.win32 != win32 {
            log::info!("pty {pid}: win32-input-mode {}", self.win32);
            if events.unbounded_send(PtyEvent::Win32(self.win32)).is_err() {
                log::debug!("pty {pid}: win32-input-mode after its session closed");
            }
        }
    }

    /// The mode after `bytes`, when they changed it.
    pub fn feed(&mut self, bytes: &[u8]) -> Option<MouseMode> {
        let was = self.mode;
        let mut rest = bytes;
        while !rest.is_empty() {
            if self.state == Csi::Ground {
                let Some(at) = memchr::memchr(0x1b, rest) else {
                    break;
                };
                self.state = Csi::Escape;
                rest = &rest[at + 1..];
                continue;
            }
            let byte = rest[0];
            rest = &rest[1..];
            self.state = match (self.state, byte) {
                (_, 0x18 | 0x1a) => Csi::Ground,
                (_, 0x1b) => Csi::Escape,
                // Mid-sequence, C0 runs and DEL is skipped, as in vte.
                (state, 0x00..=0x1f | 0x7f..=0xff) => state,
                (Csi::Escape, b'[') => Csi::Bracket,
                (Csi::Escape, b'c') => {
                    self.mode = MouseMode::default();
                    #[cfg(windows)]
                    {
                        self.win32 = false;
                    }
                    Csi::Ground
                }
                (Csi::Bracket, b'?') => {
                    self.params = vec![0];
                    self.fields = 1;
                    self.sub = false;
                    Csi::Private
                }
                (Csi::Private, b'0'..=b'9') => {
                    if !self.sub {
                        let last = self.params.last_mut().expect("a parameter in progress");
                        *last = last
                            .saturating_mul(10)
                            .saturating_add(u32::from(byte - b'0'));
                    }
                    Csi::Private
                }
                (Csi::Private, b':' | b';') if self.fields < PARAMS => {
                    self.fields += 1;
                    self.sub = byte == b':';
                    if !self.sub {
                        self.params.push(0);
                    }
                    Csi::Private
                }
                (Csi::Private, b'h' | b'l') => {
                    for &mode in &self.params {
                        self.mode.apply(mode, byte == b'h');
                        #[cfg(windows)]
                        if mode == crate::term::win32::MODE {
                            self.win32 = byte == b'h';
                        }
                    }
                    Csi::Ground
                }
                _ => Csi::Ground,
            };
        }
        (self.mode != was).then_some(self.mode)
    }
}

#[cfg(test)]
mod tests {
    use futures::channel::mpsc::unbounded;

    use super::*;
    use crate::term::mouse::{Format, Tracking};

    #[test]
    fn a_reset_drops_the_held_mode_before_the_next_read() {
        let (events, mut heard) = unbounded();
        let (mut modes, reset) = (Modes::default(), AtomicU64::new(0));
        modes.scan(b"\x1b[?1003h\x1b[?1006h", &reset, &events, 1);
        assert_eq!(modes.mode.tracking, Tracking::Any);
        reset.fetch_add(1, Ordering::Relaxed);
        modes.scan(b"\x1b[?1006h", &reset, &events, 1);
        let mode = MouseMode {
            tracking: Tracking::Off,
            format: Format::Sgr,
        };
        assert_eq!(modes.mode, mode, "the dead program's tracking stays off");
        let mut heard_all = Vec::new();
        while let Ok(PtyEvent::Mouse(mode, resets)) = heard.try_recv() {
            heard_all.push((mode.tracking, resets));
        }
        let first = (Tracking::Any, 0);
        assert_eq!(
            heard_all,
            [first, (Tracking::Off, 1)],
            "each carries the resets it saw"
        );
    }
}
