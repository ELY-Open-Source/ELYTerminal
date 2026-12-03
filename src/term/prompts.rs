use alacritty_terminal::{
    grid::{Dimensions, Row, Scroll},
    index::Line,
    term::{Term, cell::Cell},
};
use gpui::Context;

use std::collections::VecDeque;

use super::{
    tap::{MOST, RESET},
    view::TerminalView,
};

/// The target of the OSC 8 link a prompt becomes; no program names a link so.
pub(crate) const LINK: &str = "\u{7f}";

/// What a link's id starts with when it carries a prompt's number: the prompt's own link, or a program's inside it.
const NUMBERED: char = '\u{7f}';

/// What ends the id of a link on the line typed after a prompt.
const TYPED: char = 'i';

/// What starts a redraw id in a prompt's link, for a prompt its shell draws again on a resize.
const REDRAW: char = 'r';

mod resize;
pub(super) use resize::{keep, restore};

/// What the terminal's own link stamps: a prompt's cells, by its number, or the line typed after it, OSC 133 B to C, by the commands ended before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Prompt(u32),
    Input(u32),
}

/// How a mark moves the link: a prompt starts, a secondary one, its input starts, or the command ends it.
#[derive(Debug, PartialEq)]
enum Edge {
    Prompt,
    Secondary,
    Input,
    End,
}

/// What ends a prompt's link.
const CLOSE: &[u8] = b"\x1b]8;;\x07";

/// What a held sequence's rewrite comes to at most: a link with the longest target the scanner keeps.
pub(super) const SLACK: usize = MOST + 32 + RESET.len();

/// How many times its size a rewrite makes a sequence at most: a mark of 8 bytes inside a program's link becomes that link again.
pub(super) const GROWTH: usize = SLACK / 8 + 1;

const ESC: u8 = 0x1b;

/// PSReadLine 2.0.0 to 2.0.2's return to plain text: the console's white on black, two sequences.
const LEGACY: &[u8] = b"\x1b[37m\x1b[40m";

/// What 2.0.3 writes there, which takes the second sequence's place: the first passes, and this undoes it.
const PLAIN: &[u8] = b"\x1b[39m\x1b[49m";

/// The bytes of `LEGACY`'s first sequence, passed on whole once read.
const FIRST: usize = 5;

/// Controls vte skips inside an OSC.
fn ignored(byte: u8) -> bool {
    matches!(byte, 0x00..=0x06 | 0x08..=0x17 | 0x19 | 0x1c..=0x1f)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Ground,
    /// After an ESC, which waits while the parser stands where it stood before it, else has gone on.
    Escape { sent: bool },
    /// An OSC held whole, since it may be a mark or a link to rewrite.
    Held,
    /// An OSC passed on as it comes.
    Passing,
    /// An APC, DCS, SOS or PM string: no control runs.
    String,
}

/// Rewrites what goes to the parser so it stamps each prompt's cells with a link of its own, numbered per prompt.
#[derive(Default)]
pub(crate) struct Prompts {
    state: State,
    /// The escape or OSC held, from its ESC.
    held: Vec<u8>,
    /// The OSC's body as vte reads it, the controls it skips left out.
    body: Vec<u8>,
    /// The body passed the scanner's bound, so it counts for nothing.
    overflow: bool,
    /// The body itself passed it, past which the scanner reports no mark.
    cut: bool,
    /// The held OSC's ESC has gone on: it ended the OSC before.
    sent: bool,
    /// The prompt or input open now, from its mark to the next.
    open: Option<Part>,
    /// The redraw id of the prompt open now, when its shell draws it again.
    redraw: Option<u32>,
    /// The last redraw id given.
    redraws: u32,
    /// The target of a program's link open now, to open it again with a prompt's number and without.
    target: Option<Vec<u8>>,
    /// The last prompt's number.
    count: u32,
    /// Commands ended, C or D, so every prompt a shell draws again on one line shares its input's number.
    ended: u32,
    /// What goes to the parser from the last read.
    out: Vec<u8>,
    /// Whether each command end of this read is the session's shell's, as the scanner found them.
    shells: VecDeque<bool>,
    /// Resets written at the shell's prompts, for the tap to log.
    pub(crate) resets: usize,
    /// The shell reads a line, as `click` reads the marks: B or I to A, N or C.
    reading: bool,
    /// The bytes of `LEGACY` read; those after a sequence's ESC are held.
    colors: usize,
    /// `LEGACY` has become `PLAIN` in this session.
    recolored: bool,
    /// Set at the session's first such rewrite, for the tap to log.
    pub(crate) first_recolor: bool,
}

impl Prompts {
    /// Whether no sequence is under way.
    pub(crate) fn ground(&self) -> bool {
        matches!(self.colors, 0 | FIRST) && self.state == State::Ground
    }

    /// The bytes held from earlier reads.
    pub fn held(&self) -> usize {
        self.held.len() + self.aside()
    }

    /// Notes whether the next command end the rewrite meets is the session's shell's.
    pub(crate) fn heard(&mut self, shell: bool) {
        self.shells.push_back(shell);
    }

    /// What goes to the parser for `read`: marks become links, and a held start waits for its end.
    pub fn pass(&mut self, read: &[u8]) -> &[u8] {
        self.out.clear();
        let mut rest = read;
        while !rest.is_empty() {
            // Ground passes on whole, up to the next ESC.
            if self.state == State::Ground && self.colors == 0 {
                let run = memchr::memchr(ESC, rest).unwrap_or(rest.len());
                self.out.extend_from_slice(&rest[..run]);
                rest = &rest[run..];
                if rest.is_empty() {
                    break;
                }
            }
            self.take(rest[0]);
            rest = &rest[1..];
        }
        // A start the scanner saw that this read did not end stays with its read.
        self.shells.clear();
        &self.out
    }

    /// The bytes held after the ESC of the sequence `colors` is in.
    fn aside(&self) -> usize {
        match self.colors {
            0 | FIRST => 0,
            colors if colors < FIRST => colors - 1,
            colors => colors - FIRST - 1,
        }
    }

    /// On Windows, while the shell reads a line, the ten bytes of `LEGACY` in a row, whatever came before, end in default colors.
    fn take(&mut self, byte: u8) {
        if matches!(self.colors, 0 | FIRST) {
            if self.colors == FIRST && byte != ESC {
                self.colors = 0;
            }
            let second = self.colors == FIRST;
            self.step(byte);
            // vte starts an escape at every ESC; `reading` stands as the OSC it ended left it.
            if byte == ESC && cfg!(windows) && self.reading {
                self.colors = if second { FIRST + 1 } else { 1 };
            } else {
                self.colors = 0;
            }
            return;
        }
        if LEGACY[self.colors] == byte {
            self.colors += 1;
            if self.colors == FIRST {
                // The first sequence goes on whole, so the parser and the tap stand in ground.
                self.release();
                self.out.extend_from_slice(&LEGACY[1..FIRST]);
                self.state = State::Ground;
            } else if self.colors == LEGACY.len() {
                self.colors = 0;
                self.held.clear();
                self.out.extend_from_slice(PLAIN);
                self.state = State::Ground;
                self.first_recolor = !std::mem::replace(&mut self.recolored, true);
            }
            return;
        }
        // Not the pair: what was held goes on as it came; a second sequence's ESC may start the pair again.
        let (start, from) = if self.colors > FIRST {
            (1, FIRST + 1)
        } else {
            (0, 1)
        };
        let held = std::mem::replace(&mut self.colors, start);
        for &again in &LEGACY[from..held] {
            self.take(again);
        }
        self.take(byte);
    }

    fn step(&mut self, byte: u8) {
        self.state = match (self.state, byte) {
            (State::Ground, ESC) => {
                self.held.push(ESC);
                State::Escape { sent: false }
            }
            (State::Ground, _) => {
                self.out.push(byte);
                State::Ground
            }
            (State::Escape { sent }, b']') => {
                self.held.push(byte);
                self.sent = sent;
                self.body.clear();
                (self.overflow, self.cut) = (false, false);
                State::Held
            }
            (State::Escape { .. }, ESC) => {
                self.release();
                self.held.push(ESC);
                State::Escape { sent: false }
            }
            // vte runs these and stays in the escape; one that waits lets them on first, where the parser stands the same.
            (State::Escape { sent }, _) if byte == 0x07 || ignored(byte) => {
                self.out.push(byte);
                State::Escape { sent }
            }
            // vte passes DEL and high bytes by in the escape: the ESC goes on, then they.
            (State::Escape { sent }, 0x7f..=0xff) => {
                if !sent {
                    self.release();
                }
                self.out.push(byte);
                State::Escape { sent: true }
            }
            (State::Escape { .. }, b'_' | b'P' | b'X' | b'^') => {
                self.held.push(byte);
                self.release();
                State::String
            }
            (State::Escape { .. }, _) => {
                // A full reset clears the link the parser writes with.
                if byte == b'c' {
                    (self.open, self.target) = (None, None);
                    self.redraw = None;
                }
                self.held.push(byte);
                self.release();
                State::Ground
            }
            (State::Held | State::Passing, 0x07 | 0x18 | 0x1a) => {
                self.end(Some(byte));
                State::Ground
            }
            // An ESC ends the OSC: after a rewrite the parser stands in ground, else inside the OSC, so the ESC goes on.
            (State::Held | State::Passing, ESC) => {
                if self.end(None) {
                    self.held.push(ESC);
                    State::Escape { sent: false }
                } else {
                    self.out.push(ESC);
                    State::Escape { sent: true }
                }
            }
            (State::Held, _) => {
                self.held.push(byte);
                self.read(byte);
                if self.wanted() {
                    State::Held
                } else {
                    self.release();
                    State::Passing
                }
            }
            (State::Passing, _) => {
                self.out.push(byte);
                self.read(byte);
                State::Passing
            }
            // Its ESC leaves vte in the escape: send now.
            (State::String, ESC) => {
                self.out.push(ESC);
                State::Escape { sent: true }
            }
            (State::String, 0x18 | 0x1a) => {
                self.out.push(byte);
                State::Ground
            }
            (State::String, _) => {
                self.out.push(byte);
                State::String
            }
        };
    }

    /// Adds `byte` to the body as the tap's scanner does; skipped controls bound the bytes held too.
    fn read(&mut self, byte: u8) {
        if self.held.len() > 2 * MOST {
            self.overflow = true;
        }
        if ignored(byte) {
            return;
        }
        if self.body.len() < MOST {
            self.body.push(byte);
        } else {
            (self.overflow, self.cut) = (true, true);
        }
    }

    /// Whether the OSC held may be a mark, or a link that ends inside a prompt, within the scanner's bounds.
    fn wanted(&self) -> bool {
        let fits = |prefix: &[u8]| {
            let length = self.body.len().min(prefix.len());
            self.body[..length] == prefix[..length]
        };
        !self.overflow && (fits(b"133;") || (self.open.is_some() && fits(b"8;")))
    }

    fn release(&mut self) {
        self.out.append(&mut self.held);
    }

    /// The OSC ends at `end`, BEL, CAN or SUB, or at an ESC when none; true when it was rewritten.
    fn end(&mut self, end: Option<u8>) -> bool {
        // The shell's command end: what a program that died there left on goes, before the shell's own setup; the scanner kept every D whose body fits.
        let reset = !self.cut
            && mark(self.body.strip_prefix(b"133;").unwrap_or_default()) == Some(Edge::End)
            && self.body.starts_with(b"133;D")
            && self.shells.pop_front().unwrap_or(false);
        if !self.overflow {
            match self.body.strip_prefix(b"133;").and_then(mark) {
                Some(Edge::Input) => self.reading = true,
                Some(Edge::Prompt) => self.reading = false,
                Some(Edge::End) if self.body.starts_with(b"133;C") => self.reading = false,
                _ => {}
            }
        }
        let rewrite = if self.overflow {
            None
        } else if let Some(edge) = self.body.strip_prefix(b"133;").and_then(mark) {
            // A prompt or input inside a program's link carries its number on that link.
            let target = self.target.as_deref().unwrap_or(LINK.as_bytes());
            match (edge, self.open) {
                (Edge::Prompt, _) => {
                    self.count = self.count.wrapping_add(1);
                    self.open = Some(Part::Prompt(self.count));
                    self.redraw = redraws(&mut self.redraws, &self.body);
                    Some(link(Part::Prompt(self.count), target, self.redraw))
                }
                // A secondary prompt, as zsh's PS2, shares its prompt's number and is redrawn alone.
                (Edge::Secondary, Some(_)) => {
                    self.open = Some(Part::Prompt(self.count));
                    self.redraw = redraws(&mut self.redraws, &self.body);
                    Some(link(Part::Prompt(self.count), target, self.redraw))
                }
                (Edge::Secondary, None) => None,
                (Edge::Input, Some(Part::Prompt(_))) => {
                    self.open = Some(Part::Input(self.ended));
                    Some(link(Part::Input(self.ended), target, self.redraw))
                }
                (Edge::Input, _) => None,
                (Edge::End, open) => {
                    self.ended = self.ended.wrapping_add(1);
                    self.open = None;
                    open.map(|_| self.target.as_deref().map_or_else(|| CLOSE.to_vec(), plain))
                }
            }
        } else if let Some((opens, target)) = user(&self.body) {
            self.target = opens.then(|| target.to_vec());
            // Inside a prompt or input a program's link carries its number; its end takes the terminal's link up again.
            let target = if opens { target } else { LINK.as_bytes() };
            self.open.map(|part| link(part, target, self.redraw))
        } else {
            None
        };
        let rewritten = match (rewrite, self.state) {
            (Some(bytes), State::Held) => {
                self.held.clear();
                // An ESC that went on already starts the link.
                self.out.extend_from_slice(&bytes[usize::from(self.sent)..]);
                // CAN and SUB end the OSC and run as well.
                self.out.extend(end.filter(|&byte| byte != 0x07));
                true
            }
            (_, State::Held) => {
                self.held.extend(end);
                self.release();
                false
            }
            _ => {
                self.out.extend(end);
                false
            }
        };
        if reset {
            self.out.extend_from_slice(RESET);
            self.resets += 1;
        }
        rewritten
    }
}

/// A new redraw id when a mark's body says its shell draws the prompt again.
fn redraws(last: &mut u32, body: &[u8]) -> Option<u32> {
    let promised = body
        .split(|&byte| byte == b';')
        .any(|option| option == b"redraw=1");
    promised.then(|| {
        *last = last.wrapping_add(1);
        *last
    })
}

/// How a mark's body moves the link, as `marks::read` reads its letter; none for no mark.
fn mark(body: &[u8]) -> Option<Edge> {
    let (&letter, rest) = body.split_first()?;
    if !rest.is_empty() && rest[0] != b';' {
        return None;
    }
    match letter {
        b'A' | b'N' => Some(Edge::Prompt),
        b'P' if rest
            .split(|&byte| byte == b';')
            .any(|option| option == b"k=s") =>
        {
            Some(Edge::Secondary)
        }
        b'B' | b'I' => Some(Edge::Input),
        b'C' | b'D' => Some(Edge::End),
        _ => None,
    }
}

/// Whether an OSC 8 body opens a program's link, as alacritty reads its target, and that target; none for no link at all.
fn user(body: &[u8]) -> Option<(bool, &[u8])> {
    let rest = body.strip_prefix(b"8;")?;
    let target = &rest[rest.iter().position(|&byte| byte == b';')? + 1..];
    // alacritty joins the target's parts with `;`, each one empty when it is not UTF-8.
    let opens =
        target.contains(&b';') || std::str::from_utf8(target).is_ok_and(|text| !text.is_empty());
    Some((opens, target))
}

/// A link to `target` whose id carries `part`'s prompt number.
fn link(part: Part, target: &[u8], redraw: Option<u32>) -> Vec<u8> {
    let mut id = match part {
        Part::Prompt(number) => format!("{NUMBERED}{number}"),
        Part::Input(number) => format!("{NUMBERED}{number}{TYPED}"),
    };
    if let Some(number) = redraw {
        id.push(REDRAW);
        id.push_str(&number.to_string());
    }
    let mut link = format!("\x1b]8;id={id};").into_bytes();
    link.extend_from_slice(target);
    link.push(0x07);
    link
}

/// A program's link to `target`, its id its own again.
fn plain(target: &[u8]) -> Vec<u8> {
    let mut link = b"\x1b]8;;".to_vec();
    link.extend_from_slice(target);
    link.push(0x07);
    link
}

/// The prompt or input `cell` belongs to, as its link's id says.
pub(super) fn part(cell: &Cell) -> Option<Part> {
    let link = cell.hyperlink()?;
    let number = link.id().strip_prefix(NUMBERED)?;
    let number = number.split_once(REDRAW).map_or(number, |(part, _)| part);
    match number.strip_suffix(TYPED) {
        Some(typed) => typed.parse().ok().map(Part::Input),
        None => number.parse().ok().map(Part::Prompt),
    }
}

/// The redraw id of the prompt `cell` belongs to, when its shell draws it again.
fn redraw(cell: &Cell) -> Option<u32> {
    part(cell)?;
    cell.hyperlink()?.id().split_once(REDRAW)?.1.parse().ok()
}

/// Whether `cell` belongs to a prompt.
pub(super) fn prompted(cell: &Cell) -> bool {
    matches!(part(cell), Some(Part::Prompt(_)))
}

/// The number of the prompt `row` shows.
fn prompt(row: &Row<Cell>) -> Option<u32> {
    row.into_iter().find_map(|cell| match part(cell) {
        Some(Part::Prompt(number)) => Some(number),
        _ => None,
    })
}

/// The first row of the nearest prompt at or above `line`, blank rows within it passed.
pub(super) fn start<T>(term: &Term<T>, line: i32) -> Option<i32> {
    let first = term.topmost_line().0;
    let number = |line: i32| prompt(&term.grid()[Line(line)]);
    // ponytail: a scan of the rows on the way; index prompt rows if long histories lag.
    let (found, own) = (first..=line)
        .rev()
        .find_map(|line| number(line).map(|own| (line, own)))?;
    let mut start = found;
    for above in (first..found).rev() {
        match number(above) {
            Some(other) if other != own => break,
            Some(_) => start = above,
            None => {}
        }
    }
    Some(start)
}

/// The display offset that puts the prompt before or after the view's top at the top, as Ghostty jumps.
pub fn jump<T>(term: &Term<T>, up: bool) -> Option<usize> {
    let top = -(term.grid().display_offset() as i32);
    let (first, last) = (term.topmost_line().0, term.bottommost_line().0);
    let number = |line: i32| prompt(&term.grid()[Line(line)]);
    let found = if up {
        start(term, top - 1)?
    } else {
        // The prompt at or above the view's top may go on below it; the next one starts.
        let here = (first..=top).rev().find_map(number);
        (top + 1..=last).find(|&line| number(line).is_some_and(|other| Some(other) != here))?
    };
    // A prompt on the screen means the bottom, which the view cannot pass.
    Some((-found).max(0) as usize)
}

impl TerminalView {
    /// Scrolls to the prompt before or after the view's top; with none there, nothing moves.
    pub(super) fn scroll_to_prompt(&mut self, up: bool, cx: &mut Context<Self>) {
        let mut term = self.pty.term.lock();
        let Some(offset) = jump(&term, up) else {
            log::debug!(
                "terminal {}: no prompt {}",
                self.pty.pid,
                if up { "above" } else { "below" }
            );
            return;
        };
        let delta = offset as i32 - term.grid().display_offset() as i32;
        term.scroll_display(Scroll::Delta(delta));
        drop(term);
        log::debug!("terminal {}: to the prompt {offset} lines up", self.pty.pid);
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
