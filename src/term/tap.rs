use std::{
    io,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};

use alacritty_terminal::{
    event::{Event as TermEvent, OnResize, WindowSize},
    sync::FairMutex,
    term::{Term, test::TermSize},
    tty::{ChildEvent, EventedPty, EventedReadWrite},
};
use futures::channel::mpsc::UnboundedSender;
use polling::{Event, PollMode, Poller};

use super::{
    clipboard,
    graphics::Shared,
    marks,
    notify::{self, Kitty},
    prompts::{self, Prompts},
    pty::{Listener, PtyEvent},
    status::{self, Holder},
    titles::{self, Titles},
};

/// The longest OSC body kept; longer ones are dropped whole.
pub(super) const MOST: usize = 4096;

/// alacritty's `MAX_LOCKED_READ`: the bytes one turn of its loop reads.
#[cfg(windows)]
pub(super) const TURN: usize = u16::MAX as usize;

/// A session's grid and its graphics, which hold the cell's pixels.
type Grid = (Arc<FairMutex<Term<Listener>>>, Arc<Mutex<Shared>>);

/// A pty whose reader shows each byte to its scanners before the parser.
pub(crate) struct Tapped<P> {
    /// The master's copy, naming the foreground group; drops before `inner`.
    #[cfg(unix)]
    master: Option<(std::fs::File, bool)>,
    pub inner: P,
    /// The grid and its graphics' cell each resize sizes with the pty; the tap's own tests run without them.
    grid: Option<Grid>,
    scanner: Osc,
    modes: Modes,
    prompts: Prompts,
    kitty: Kitty,
    titles: Titles,
    events: UnboundedSender<PtyEvent>,
    pid: u32,
    /// A reset the view asked for, which the next read in ground carries.
    wake: Arc<Wake>,
    /// What the parser holds that the scanners do not, which a reset would split.
    edge: Edge,
    /// When the program last wrote.
    spoke: Instant,
    last: Option<PathBuf>,
    /// What the session's shell is known to do.
    shell: Shell,
    /// Bytes since the pty ran dry or the loop woke.
    #[cfg(windows)]
    unwoken: usize,
}

impl<P> Tapped<P> {
    pub fn new(inner: P, events: UnboundedSender<PtyEvent>, pid: u32, wake: Arc<Wake>) -> Self {
        Self {
            inner,
            grid: None,
            scanner: Osc::default(),
            modes: Modes::default(),
            prompts: Prompts::default(),
            kitty: Kitty::default(),
            titles: Titles::default(),
            events,
            pid,
            wake,
            edge: Edge::default(),
            spoke: Instant::now(),
            last: None,
            shell: Shell::default(),
            #[cfg(windows)]
            unwoken: 0,
            #[cfg(unix)]
            master: None,
        }
    }

    /// Names, by `master`, the process group each report comes from.
    #[cfg(unix)]
    pub fn holding(mut self, master: std::fs::File, login: bool) -> Self {
        self.master = Some((master, login));
        self
    }

    /// Sizes `term` and its graphics' cell with the pty at each resize.
    pub fn sizing(
        mut self,
        term: Arc<FairMutex<Term<Listener>>>,
        graphics: Arc<Mutex<Shared>>,
    ) -> Self {
        self.grid = Some((term, graphics));
        self
    }

    /// The session's shell, started or not, and its token.
    pub fn started(mut self, (shell, token): (bool, Option<&str>)) -> Self {
        self.shell.started = shell;
        self.shell.token = token.map(|token| token.as_bytes().to_vec());
        self
    }
}

impl<P: EventedReadWrite> io::Read for Tapped<P> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            // What a rewrite adds stays inside the buffer, with room for the held sequence's own.
            let room = buf
                .len()
                .saturating_sub(self.prompts.held() + prompts::SLACK);
            let take = room / prompts::GROWTH;
            if take == 0 {
                return Ok(0);
            }
            let (count, dry) = self.fill_resetting(buf, take)?;
            let passed = self.pass(buf, count);
            self.settle(&buf[..passed]);
            #[cfg(windows)]
            self.keep_waking(passed, dry);
            // Zero would end alacritty's turn while bytes wait.
            if passed > 0 || dry {
                return Ok(passed);
            }
        }
    }
}

impl<P: EventedReadWrite> Tapped<P> {
    /// Fills `buf`; true once the pty ran dry.
    fn fill(&mut self, buf: &mut [u8]) -> io::Result<(usize, bool)> {
        let mut count = 0;
        while count < buf.len() {
            match io::Read::read(self.inner.reader(), &mut buf[count..]) {
                Ok(0) => return Ok((count, true)),
                Ok(got) => count += got,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if count == 0 => return Err(error),
                // The error comes again at the next read.
                Err(_) => return Ok((count, true)),
            }
        }
        Ok((count, false))
    }

    /// Scans `buf[..count]`; the parser's bytes start `buf`, their count returned.
    fn pass(&mut self, buf: &mut [u8], count: usize) -> usize {
        let read = &buf[..count];
        let (events, pid, last) = (&self.events, self.pid, &mut self.last);
        let (kitty, titles, shell) = (&mut self.kitty, &mut self.titles, &mut self.shell);
        let rewriter = &mut self.prompts;
        #[cfg(unix)]
        let (holder, prompts, own) = (
            || holder(self.master.as_ref(), pid),
            |group: Option<i32>, click| group.is_some_and(|group| prompts(group, click, pid)),
            |_| foreground(self.master.as_ref(), pid).is_some_and(|group| leads(group, pid)),
        );
        #[cfg(windows)]
        let (holder, prompts, own) = (
            || None,
            |group: Option<i32>, _| group.is_none() && nested(pid),
            |ours| if ours { idle(pid) } else { nested(pid) },
        );
        self.scanner.feed(read, &mut |found| {
            report(
                found,
                events,
                pid,
                last,
                (kitty, titles, shell, rewriter),
                (&holder, &prompts, &own),
            )
        });
        let out = self.prompts.pass(&buf[..count]);
        let passed = out.len();
        buf[..passed].copy_from_slice(out);
        // The mouse modes follow what the parser meets, the resets written in too.
        self.modes.scan(&buf[..passed], events, pid);
        if std::mem::take(&mut self.prompts.resets) > 0 {
            log::info!("pty {pid}: the shell's prompt after a command resets input modes");
        }
        if std::mem::take(&mut self.prompts.first_recolor) {
            log::info!(
                "pty {pid}: PSReadLine 2.0's white on black in the line read draws in default colors"
            );
        }
        passed
    }

    /// Wakes alacritty's loop when bytes wait unread (alacritty#8147).
    #[cfg(windows)]
    fn keep_waking(&mut self, passed: usize, dry: bool) {
        if dry {
            self.unwoken = 0;
            return;
        }
        self.unwoken += passed;
        if self.unwoken < TURN {
            return;
        }
        self.unwoken = 0;
        log::debug!(
            "pty {}: a turn's bytes read, more may wait; waking the loop",
            self.pid
        );
        self.wake.ring(self.pid);
    }
}

/// Sends the session what the scanner found, with `holder`'s group.
fn report(
    found: Found,
    events: &UnboundedSender<PtyEvent>,
    pid: u32,
    last: &mut Option<PathBuf>,
    (kitty, titles, shell, rewriter): (&mut Kitty, &mut Titles, &mut Shell, &mut Prompts),
    (holder, prompts, own): Reads,
) {
    let event = match found {
        Found::Reset => {
            log::debug!("pty {pid}: a full reset");
            titles.reset();
            PtyEvent::Reset
        }
        Found::Push => {
            titles.push();
            return;
        }
        Found::Pop => match titles.pop() {
            Some(title) => PtyEvent::Title(title),
            None => return,
        },
        Found::Long(body) => match body.strip_prefix(b"5522;").and_then(clipboard::long) {
            Some(packet) => PtyEvent::Clipboard(packet),
            None => return,
        },
        Found::Osc(body, length) => {
            if let Some(mark) = body.strip_prefix(b"133;").and_then(marks::read) {
                let (holder, ends) = held(mark, body, pid, shell, (holder, prompts, own));
                // The rewriter takes a verdict for each D whose body the scanner kept.
                if let Some(ends) = ends {
                    rewriter.heard(ends);
                }
                log::debug!("pty {pid}: {mark:?} held by {holder:?}");
                PtyEvent::Mark(mark, holder)
            } else if let Some(status) = body
                .strip_prefix(b"7501;")
                .and_then(|rest| status::read(rest, length))
            {
                let group = holder();
                log::debug!("pty {pid}: {status:?} from group {group:?}");
                PtyEvent::Status(status, group)
            } else if let Some(rest) = body.strip_prefix(b"5522;") {
                match clipboard::read(rest) {
                    Some(packet) => PtyEvent::Clipboard(packet),
                    None => return,
                }
            } else if let Some(ask) = notify::ask(body, kitty) {
                let group = holder();
                log::debug!("pty {pid}: {ask:?} from group {group:?}");
                PtyEvent::Ask(ask, group)
            } else if let Some(event) = folder::event(body, last, pid) {
                event
            } else if let Some(rest) = body
                .strip_prefix(b"0;")
                .or_else(|| body.strip_prefix(b"2;"))
            {
                PtyEvent::Title(titles.set(rest))
            } else {
                return;
            }
        }
    };
    if events.unbounded_send(event).is_err() {
        log::debug!("pty {pid}: an event after its session closed");
    }
}

impl<P: EventedReadWrite> EventedReadWrite for Tapped<P> {
    type Reader = Self;
    type Writer = P::Writer;

    unsafe fn register(
        &mut self,
        poll: &Arc<Poller>,
        event: Event,
        mode: PollMode,
    ) -> io::Result<()> {
        #[cfg(windows)]
        self.wake.keep(Some(poll.clone()));
        #[cfg(unix)]
        unsafe {
            poll.add_with_mode(self.wake.ear(), Event::readable(event.key), PollMode::Level)?;
        }
        unsafe { self.inner.register(poll, event, mode) }
    }

    fn reregister(&mut self, poll: &Arc<Poller>, event: Event, mode: PollMode) -> io::Result<()> {
        #[cfg(windows)]
        self.wake.keep(Some(poll.clone()));
        #[cfg(unix)]
        poll.modify_with_mode(self.wake.ear(), Event::readable(event.key), PollMode::Level)?;
        self.inner.reregister(poll, event, mode)
    }

    fn deregister(&mut self, poll: &Arc<Poller>) -> io::Result<()> {
        #[cfg(windows)]
        self.wake.keep(None);
        #[cfg(unix)]
        poll.delete(self.wake.ear())?;
        self.inner.deregister(poll)
    }

    fn reader(&mut self) -> &mut Self {
        self
    }

    fn writer(&mut self) -> &mut P::Writer {
        self.inner.writer()
    }
}

impl<P: EventedPty> EventedPty for Tapped<P> {
    fn next_child_event(&mut self) -> Option<ChildEvent> {
        self.inner.next_child_event()
    }
}

impl<P: OnResize> OnResize for Tapped<P> {
    /// Sizes the grid, then the pty, on the loop once what the program wrote for the old size is parsed.
    fn on_resize(&mut self, size: WindowSize) {
        if let Some((term, graphics)) = &self.grid {
            let mut term = term.lock();
            // The cell's pixels go with the counts: one size, as the program is told it.
            let cell = (size.cell_width.into(), size.cell_height.into());
            graphics.lock().expect("graphics: a holder panicked").cell = cell;
            let kept = prompts::keep(&mut term, size.num_cols.into());
            term.resize(TermSize::new(size.num_cols.into(), size.num_lines.into()));
            if let Some(kept) = kept {
                prompts::restore(&mut term, kept);
            }
        }
        self.inner.on_resize(size);
        // The view draws the new size though no output follows.
        if self
            .events
            .unbounded_send(PtyEvent::Term(TermEvent::Wakeup))
            .is_err()
        {
            log::debug!("pty {}: resized after its session closed", self.pid);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Ground,
    Escape,
    Osc,
    Csi,
}

/// What the scanner finds: an OSC's body with the sequence's length from OSC through ST, a full reset, or the title stack's push and pop.
pub(crate) enum Found<'a> {
    Osc(&'a [u8], usize),
    /// An OSC past its bound: the body kept before it.
    Long(&'a [u8]),
    Reset,
    Push,
    Pop,
}

/// Finds each OSC body across reads, ended as vte ends it: at BEL, ESC, CAN or SUB, each full reset, and CSI 22 t and 23 t.
#[derive(Default)]
pub(crate) struct Osc {
    state: State,
    body: Vec<u8>,
    /// The sequence's bytes so far, the controls the body leaves out too.
    length: usize,
    overflow: bool,
    /// A CSI's first parameter while it reads as a plain number, and its fields so far.
    first: Option<u32>,
    fields: usize,
}

impl Osc {
    /// Whether no sequence is under way.
    pub(crate) fn ground(&self) -> bool {
        self.state == State::Ground
    }

    pub fn feed(&mut self, bytes: &[u8], found: &mut impl FnMut(Found)) {
        let mut rest = bytes;
        while !rest.is_empty() {
            if self.state == State::Ground {
                match memchr::memchr(0x1b, rest) {
                    Some(at) => {
                        self.state = State::Escape;
                        rest = &rest[at + 1..];
                    }
                    None => return,
                }
                continue;
            }
            let byte = rest[0];
            rest = &rest[1..];
            self.state = match (self.state, byte) {
                (State::Escape, b']') => {
                    self.body.clear();
                    self.length = 2;
                    self.overflow = false;
                    State::Osc
                }
                (State::Escape, b'c') => {
                    found(Found::Reset);
                    State::Ground
                }
                (State::Escape, b'[') => {
                    self.first = Some(0);
                    self.fields = 1;
                    State::Csi
                }
                // vte runs controls in an escape, passes DEL and high bytes by, and stays there.
                (State::Escape, 0x00..=0x17 | 0x19 | 0x1b..=0x1f | 0x7f..=0xff) => State::Escape,
                (State::Escape, _) => State::Ground,
                (State::Osc, 0x07 | 0x18 | 0x1a) => {
                    self.finish(1, found);
                    State::Ground
                }
                // ESC ends the body, then reads as an escape: `\` makes ST, counted so.
                (State::Osc, 0x1b) => {
                    self.finish(2, found);
                    State::Escape
                }
                (State::Osc, 0x00..=0x06 | 0x08..=0x17 | 0x19 | 0x1c..=0x1f)
                    if !self.body.starts_with(b"5522;") =>
                {
                    self.length += 1;
                    State::Osc
                }
                (State::Osc, byte) => {
                    self.length += 1;
                    if self.body.len() < self.most() {
                        self.body.push(byte);
                    } else {
                        self.overflow = true;
                    }
                    State::Osc
                }
                // In a CSI, as in vte: CAN and SUB cancel, ESC restarts, controls run, DEL and high bytes pass by.
                (State::Csi, 0x18 | 0x1a) => State::Ground,
                (State::Csi, 0x1b) => State::Escape,
                (State::Csi, 0x00..=0x1f | 0x7f..=0xff) => State::Csi,
                (State::Csi, b'0'..=b'9') => {
                    if self.fields == 1 {
                        self.first = self.first.map(|first| {
                            first
                                .saturating_mul(10)
                                .saturating_add(u32::from(byte - b'0'))
                        });
                    }
                    State::Csi
                }
                (State::Csi, b';' | b':') => {
                    self.fields += 1;
                    State::Csi
                }
                (State::Csi, b't') => {
                    match self.first.filter(|_| self.fields <= PARAMS) {
                        Some(22) => found(Found::Push),
                        Some(23) => found(Found::Pop),
                        _ => {}
                    }
                    State::Ground
                }
                (State::Csi, 0x40..=0x7e) => State::Ground,
                // A private marker or an intermediate makes another sequence.
                (State::Csi, _) => {
                    self.first = None;
                    State::Csi
                }
                (State::Ground, _) => unreachable!("ground scans by position"),
            };
        }
    }

    /// The longest body kept: an OSC 99's holds its payload past its metadata, a title's more.
    fn most(&self) -> usize {
        if self.body.starts_with(b"99;") {
            notify::BODY
        } else if self.body.starts_with(b"5522;") {
            clipboard::BODY
        } else if self.body.starts_with(b"0;") || self.body.starts_with(b"2;") {
            titles::LONGEST
        } else {
            MOST
        }
    }

    fn finish(&mut self, end: usize, found: &mut impl FnMut(Found)) {
        if self.overflow {
            log::warn!("pty: an OSC over {} bytes dropped", self.most());
            found(Found::Long(&self.body));
        } else {
            found(Found::Osc(&self.body, self.length + end));
        }
        self.body.clear();
    }
}

/// The most values, subparameters too, one sequence holds before vte drops it.
const PARAMS: usize = 32;

pub(in crate::term) mod folder;
mod holder;
mod modes;
#[cfg(test)]
mod tests;
mod wake;

use holder::{Reads, Shell, held};
#[cfg(unix)]
use holder::{foreground, holder, leads, prompts};
#[cfg(windows)]
use holder::{idle, nested};
pub(crate) use modes::Modes;
use wake::Edge;
pub(crate) use wake::RESET;
pub use wake::{QUIET, Wake};
