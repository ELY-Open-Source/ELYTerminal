use std::{
    collections::HashMap,
    path::PathBuf,
    process::ExitStatus,
    rc::Rc,
    time::{Duration, Instant},
};

use alacritty_terminal::{
    event::Event,
    grid::Dimensions,
    term::{ClipboardType, TermMode},
    vte::ansi::CursorShape,
};
use ely_gpui_component::{
    forms::{Copy, Paste, SelectAll},
    lists::TreeDrag,
    theme::ActiveTheme,
};
use futures::StreamExt;
use gpui::{
    Bounds, Context, EventEmitter, ExternalPaths, FocusHandle, Focusable, IntoElement, MouseButton,
    ParentElement, Pixels, Render, SharedString, Styled, Subscription, Task, Window, canvas, div,
    prelude::*, px,
};

use super::{
    click::Shell,
    clipboard,
    find::Finder,
    fonts::look,
    frame::frame,
    graphics::{Pictures, runs},
    ink::Ink,
    input::{self, Clear, Find, Held, NextPrompt, PreviousPrompt, ResetModes, Went},
    marks::Mark,
    mouse::MouseMode,
    paint,
    pointer::Pointer,
    pty::{Events, Pty, PtyEvent, config, fit},
    reports::Notices,
    scrollbar::{self, Span},
    status::{Records, State},
    zoom,
};
use crate::{settings::SettingsStore, themes};

/// How long the cursor shows, then hides, while it blinks.
pub const BLINK: Duration = Duration::from_millis(600);

/// How long the cursor glides to a new cell.
const GLIDE: Duration = Duration::from_millis(90);

/// What a terminal tells its owner.
#[derive(Clone, Debug, PartialEq)]
pub enum TerminalEvent {
    Title(String),
    Folder(PathBuf, Option<String>),
    Bell,
    /// The state its row shows changed, to this one.
    Shows(Option<State>),
    /// Its last command's status changed, to this one.
    Ended(Option<i32>),
    Exited(ExitStatus),
    /// A Files node's drag landed on it: the node's tree key.
    Dragged(SharedString),
    Focused,
}

/// A program on a pseudo-terminal, drawn cell by cell in the theme and font the settings choose.
pub struct TerminalView {
    pub(super) pty: Pty,
    pub(super) focus: FocusHandle,
    /// Text an input method is composing, drawn at the cursor.
    pub(super) marked: Option<String>,
    /// The cursor's cell in the window, from the last layout.
    pub(super) caret: Bounds<Pixels>,
    /// The cursor's glide to `target`: where it was drawn and when it set off.
    glide: Option<((f32, f32), Instant)>,
    /// The cell the cursor heads for; a new one starts a glide.
    target: Option<(usize, usize)>,
    pub(super) pointer: Pointer,
    /// The mouse mode, as the tap follows it.
    pub(super) mouse: MouseMode,
    /// Kitty graphics' textures.
    pictures: Pictures,
    /// Keys go as Windows' records, as ConPTY asks.
    #[cfg(windows)]
    pub(super) win32: bool,
    /// herdr's client leads the session, so herdr opens its panes' links.
    pub(super) herdr: bool,
    /// Keys whose press this terminal saw, so their releases may go out, each with how its press went.
    pub(super) held: HashMap<Held, Went>,
    pub(super) finder: Option<Finder>,
    pub(super) size: (usize, usize),
    /// How many folders the program has reported.
    pub(super) reports: u64,
    /// What programs say they are doing, OSC 7501.
    pub(super) records: Records,
    /// The status its shell's last command ended with; none before one, or when it gave none.
    pub(super) ended: Option<i32>,
    /// A command started, as OSC 133 C says, since the last one ended, at the moment C came.
    pub(super) ran: Option<Instant>,
    /// Where the shell stands, as its OSC 133 marks say.
    pub(super) shell: Shell,
    /// The system notifications it posted.
    pub(super) notices: Notices,
    /// kitty's clipboard protocol: its write, grants and read asking.
    pub(super) clips: clipboard::Session,
    /// A paste that waits for the user's word.
    pub(super) pasting: Option<String>,
    /// The program's title; empty while it names none.
    pub(super) title: String,
    /// It is the session shown.
    pub(super) front: bool,
    /// Its window is active.
    pub(super) active: bool,
    cell: (u16, u16),
    /// Focused in an active window, as the program last heard.
    focused: bool,
    blinking: bool,
    shown: bool,
    /// The kitty keyboard flags, as the parser last left them.
    pub(super) kitty: TermMode,
    _events: Task<()>,
    _blink: Task<()>,
    /// Wakes the view at its animations' next frame.
    animate: Option<Task<()>>,
    /// Packs idle history once output and scrolling rest.
    _compactor: Task<()>,
    /// When output last came or the view last moved.
    stirred: Instant,
    /// The view's place in the history as last drawn.
    offset: usize,
    _herdr: Task<()>,
    _focus: [Subscription; 3],
    _settings: Subscription,
    _zoom: Subscription,
}

impl EventEmitter<TerminalEvent> for TerminalView {}

impl Focusable for TerminalView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TerminalView {
    /// Draws `pty`; the first layout fits its grid to the box.
    pub fn new(pty: Pty, events: Events, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let size = {
            let term = pty.term.lock();
            (term.columns(), term.screen_lines())
        };
        let focus = cx.focus_handle().tab_stop(true);
        let refocus =
            |view: &mut Self, window: &mut Window, cx: &mut Context<Self>| view.refocus(window, cx);
        Self {
            pty,
            _focus: [
                cx.observe_window_activation(window, refocus),
                cx.on_focus(&focus, window, refocus),
                cx.on_blur(&focus, window, refocus),
            ],
            focus,
            marked: None,
            caret: Bounds::default(),
            glide: None,
            target: None,
            pointer: Pointer::default(),
            mouse: MouseMode::default(),
            pictures: Pictures::default(),
            #[cfg(windows)]
            win32: false,
            herdr: false,
            held: HashMap::new(),
            finder: None,
            size,
            reports: 0,
            records: Records::default(),
            ended: None,
            ran: None,
            shell: Shell::Busy,
            notices: Notices::default(),
            clips: clipboard::Session::default(),
            pasting: None,
            title: String::new(),
            front: true,
            active: false,
            cell: (8, 16),
            focused: false,
            blinking: false,
            shown: true,
            kitty: TermMode::empty(),
            _events: Self::pump(events, cx),
            _blink: Self::blink(cx),
            animate: None,
            _compactor: Self::compactor(cx),
            stirred: Instant::now(),
            offset: 0,
            _herdr: super::herdr::follow(cx),
            _settings: cx.observe_global::<SettingsStore>(|view, cx| {
                view.pty
                    .term
                    .lock()
                    .set_options(config(SettingsStore::get(cx)));
                view.search(false, cx);
                cx.notify();
            }),
            _zoom: cx.observe_global::<zoom::Enlarged>(|_, cx| cx.notify()),
        }
    }

    pub fn pid(&self) -> u32 {
        self.pty.pid
    }

    /// Where the cursor is drawn on its way to `to`, in cells.
    pub(super) fn glide_position(&self, to: (usize, usize)) -> (f32, f32) {
        let end = (to.0 as f32, to.1 as f32);
        match self.glide {
            Some((from, start)) if self.target == Some(to) => {
                let t = start.elapsed().as_secs_f32() / GLIDE.as_secs_f32();
                if t >= 1. {
                    return end;
                }
                let e = t * t * (3. - 2. * t);
                (from.0 + (end.0 - from.0) * e, from.1 + (end.1 - from.1) * e)
            }
            _ => end,
        }
    }

    /// Starts a glide from where the cursor is drawn when its cell changes.
    fn follow(&mut self, target: Option<(usize, usize)>, smooth: bool) {
        match (self.target, target) {
            (_, None) => self.glide = None,
            (Some(from), Some(to)) if smooth && from != to => {
                self.glide = Some((self.glide_position(from), Instant::now()));
            }
            (_, Some(_)) if !smooth => self.glide = None,
            _ => {}
        }
        self.target = target;
    }

    /// What programs in this terminal say they are doing.
    pub fn records(&self) -> &Records {
        &self.records
    }

    /// The last command's status; none while a command runs.
    pub fn ended(&self) -> Option<i32> {
        self.ended
    }

    /// Whether it is the session shown: one shown in an active window posts no notification.
    pub fn set_front(&mut self, front: bool, window: &mut Window) {
        if front && !self.front {
            // A hidden session's animations paused; their gaps start afresh.
            self.pty.graphics().resume();
        } else if !front {
            paint::drop_pictures(self.pictures.release(), window);
            // Shown again, the cursor starts where it stands.
            (self.glide, self.target) = (None, None);
        }
        self.front = front;
    }

    fn pump(mut events: Events, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            while let Some(first) = events.next().await {
                let mut batch = vec![first];
                while let Ok(more) = events.try_recv() {
                    batch.push(more);
                }
                if view.update(cx, |view, cx| view.handle(batch, cx)).is_err() {
                    break;
                }
            }
        })
    }

    fn blink(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(BLINK).await;
                let ticked = view.update(cx, |view, cx| {
                    if view.blinking {
                        view.shown = !view.shown;
                        cx.notify();
                    }
                });
                if ticked.is_err() {
                    break;
                }
            }
        })
    }

    /// Fits the grid to `columns` by `lines`; true when the size changed.
    pub(super) fn fit(&mut self, columns: usize, lines: usize, cx: &mut Context<Self>) -> bool {
        let fitted = fit(columns, lines, self.cell);
        let size = (usize::from(fitted.num_cols), usize::from(fitted.num_lines));
        if size == self.size {
            return false;
        }
        self.size = size;
        self.pty.resize(size, self.cell);
        log::debug!("terminal {}: {} by {}", self.pty.pid, size.0, size.1);
        self.search(false, cx);
        true
    }

    /// Tells a program that asked, by mode 1004, when the terminal gains or loses focus.
    fn refocus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = window.is_window_active();
        // Its release may land in another app.
        if !self.active {
            self.end_selection(cx);
        }
        let focused = self.focus.is_focused(window) && window.is_window_active();
        if focused != self.focused {
            self.focused = focused;
            let asked = self.pty.term.lock().mode().contains(TermMode::FOCUS_IN_OUT);
            log::debug!(
                "terminal {}: focus {}{}",
                self.pty.pid,
                if focused { "in" } else { "out" },
                if asked { ", reported" } else { "" }
            );
            if asked {
                self.pty.write(if focused {
                    &b"\x1b[I"[..]
                } else {
                    &b"\x1b[O"[..]
                });
            }
        }
        cx.notify();
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = SettingsStore::get(cx).clone();
        let theme = themes::active(&settings, window.appearance(), cx);
        let term = self.pty.term.lock();
        let ink = Ink::new(&theme, term.colors());
        let lit = self.finder.as_ref().map_or_else(Vec::new, |finder| {
            finder.lit(&term, cx.theme().colors.warning)
        });
        let link = self
            .pointer
            .hover
            .and_then(|_| self.pointer.hovered(window.mouse_position(), self.size))
            .and_then(|(column, row)| {
                super::links::hit_at(
                    &term,
                    alacritty_terminal::index::Point::new(
                        alacritty_terminal::index::Line(
                            row as i32 - term.grid().display_offset() as i32,
                        ),
                        alacritty_terminal::index::Column(column),
                    ),
                )
            });
        let shown = frame(&term, &ink, &lit, link.as_ref());
        let mut graphics = self.pty.graphics();
        // Only a drawn session ticks; a hidden one pauses.
        let next = graphics.tick(Instant::now());
        let (pictures, stale) = self.pictures.shown(
            &graphics,
            &runs(&term),
            term.grid().display_offset(),
            (term.columns(), term.screen_lines()),
        );
        drop(graphics);
        self.animate = next.map(|delay| {
            cx.spawn(async move |view, cx| {
                cx.background_executor().timer(delay).await;
                view.update(cx, |_, cx| cx.notify()).ok();
            })
        });
        let blinks = term.cursor_style().blinking;
        let span = Span::of(&term);
        let offset = term.grid().display_offset();
        drop(term);
        if offset != self.offset {
            self.offset = offset;
            self.stirred = Instant::now();
        }
        let focused = self.focus.is_focused(window) && window.is_window_active();
        self.blinking = focused && blinks;
        if !self.blinking {
            self.shown = true;
        }
        let cursor = shown
            .cursor
            .clone()
            .and_then(|cursor| match (focused, self.shown) {
                (false, _) => Some((cursor, CursorShape::HollowBlock)),
                (true, false) => None,
                (true, true) => {
                    let shape = cursor.shape;
                    Some((cursor, shape))
                }
            });
        let target = cursor.as_ref().map(|(c, _)| (c.row, c.column));
        self.follow(target, settings.cursor_smooth);
        let root = div()
            .id(("terminal", cx.entity_id()))
            .key_context(input::CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(Self::key_up))
            .on_action(cx.listener(|view, _: &Copy, _, cx| view.copy(cx)))
            .on_action(cx.listener(|view, _: &Paste, _, cx| view.paste(cx)))
            .on_action(cx.listener(|view, _: &SelectAll, _, cx| view.select_all(cx)))
            .on_action(cx.listener(|view, _: &Find, window, cx| view.find(window, cx)))
            .on_action(cx.listener(|view, _: &Clear, _, cx| view.clear(cx)))
            .on_action(cx.listener(|view, _: &ResetModes, _, cx| view.reset_modes(cx)))
            .on_action(cx.listener(|v, _: &PreviousPrompt, _, cx| v.scroll_to_prompt(true, cx)))
            .on_action(cx.listener(|view, _: &NextPrompt, _, cx| view.scroll_to_prompt(false, cx)))
            .on_any_mouse_down(cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(|view, hovered: &bool, window, cx| {
                view.pointer.hover = hovered.then(|| window.mouse_position());
                cx.notify();
            }))
            .on_scroll(cx.listener(Self::wheel))
            .on_drop(cx.listener(|view, paths: &ExternalPaths, _, cx| view.drop_paths(paths, cx)))
            .on_drop(cx.listener(|view, drag: &TreeDrag, _, cx| view.dragged(drag, cx)))
            .size_full()
            .px(px(settings.padding_x))
            .py(px(settings.padding_y))
            // The window's glass grounds the theme's background; a program's own paints over it.
            .when(ink.bg != theme.background, |root| {
                root.bg(ink.bg.alpha(settings.background_opacity))
            });
        let root = [MouseButton::Left, MouseButton::Middle, MouseButton::Right]
            .into_iter()
            .fold(root, |root, button| {
                root.on_mouse_up(button, cx.listener(Self::mouse_up))
                    .on_mouse_up_out(button, cx.listener(Self::mouse_up))
            });
        let root = match look(&settings, zoom::size(cx), &ink, window) {
            Ok(look) => {
                // Device pixels, as kitty reports them, so images draw crisp.
                let scale = window.scale_factor();
                let cell = (
                    (f32::from(look.cell.width) * scale).round() as u16,
                    (f32::from(look.cell.height) * scale).round() as u16,
                );
                if cell != self.cell {
                    log::debug!("terminal {}: a cell is {cell:?} pixels", self.pty.pid);
                    self.cell = cell;
                    let mut graphics = self.pty.graphics();
                    graphics.cell = (cell.0.into(), cell.1.into());
                    drop(graphics);
                    self.pty.resize(self.size, cell);
                }
                let preedit = self.marked.clone();
                root.child(paint::grid(
                    cx.entity(),
                    Rc::new(shown),
                    cursor,
                    preedit,
                    look,
                    (pictures, stale),
                ))
            }
            Err(error) => {
                log::error!("terminal {}: {error:#}", self.pty.pid);
                root.text_color(ink.fg).child(format!("{error:#}"))
            }
        };
        let this = cx.entity();
        div()
            .relative()
            .size_full()
            .child(root)
            .children(scrollbar::bar(span, window, cx))
            .child(canvas(
                |_, _, _| {},
                move |_, _, window, cx| super::pointer::follow_drag(&this, window, cx),
            ))
            .children(
                self.find_box(cx)
                    .map(|found| div().absolute().top_2().right_4().child(found)),
            )
            .children(self.clipboard_prompt(cx))
            .children(self.paste_prompt(cx))
    }
}

mod events;
