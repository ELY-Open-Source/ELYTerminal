//! The terminal's scrollbar: a thumb over the history, thin at rest and Ely's own width under the pointer or a drag, that a drag moves through it, whatever the wheel is bound to.

use std::{cell::Cell, rc::Rc};

use alacritty_terminal::{
    grid::{Dimensions, Scroll},
    term::Term,
};
use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, DispatchPhase, DragMoveEvent, EmptyView,
    EntityId, FileDropEvent, Hitbox, HitboxBehavior, InteractiveElement, IntoElement, MouseButton,
    MouseExitEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    StatefulInteractiveElement, Styled, Window, canvas, div, fill, point, relative, size,
};

use super::view::TerminalView;

thread_local! {
    /// The view whose thumb a drag holds now.
    static HELD: Cell<Option<EntityId>> = const { Cell::new(None) };
}

/// A drag of the thumb: its view, how far down the history the view stood as it began, the drag's first point, and whether it began.
pub(super) struct ThumbDrag {
    owner: EntityId,
    from: f32,
    anchor: Rc<Cell<Option<Pixels>>>,
    held: Cell<bool>,
}

impl Drop for ThumbDrag {
    /// gpui drops the drag's value once the drag ends.
    fn drop(&mut self) {
        if self.held.get() {
            HELD.set(None);
        }
    }
}

/// Where the view stands in the history: the lines above the screen, the screen's lines, and how far up the view is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Span {
    history: usize,
    screen: usize,
    offset: usize,
}

impl Span {
    pub(super) fn of<T>(term: &Term<T>) -> Self {
        Self {
            history: term.grid().history_size(),
            screen: term.screen_lines(),
            offset: term.grid().display_offset(),
        }
    }

    /// The thumb's share of the track.
    fn share(self) -> f32 {
        self.screen as f32 / (self.history + self.screen) as f32
    }

    /// How far down the history the view stands: 0 at its top, 1 at the bottom.
    fn ratio(self) -> f32 {
        1.0 - self.offset as f32 / self.history as f32
    }

    /// How far up the view stands with the thumb `ratio` down the track.
    fn offset_at(self, ratio: f32) -> usize {
        ((1.0 - ratio.clamp(0.0, 1.0)) * self.history as f32).round() as usize
    }
}

/// The thumb's top and length along a track `height` long.
fn thumb(span: Span, height: Pixels, min_thumb: Pixels) -> (Pixels, Pixels) {
    let length = (height * span.share()).max(min_thumb).min(height);
    ((height - length) * span.ratio(), length)
}

/// The pointer in the terminals' window, as last heard.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pointer {
    /// Whether a move or an exit was heard yet.
    heard: bool,
    inside: bool,
    released: bool,
    /// Released while the window did not hover, as Windows' file drop.
    dropped: bool,
}

/// What a window hears of the pointer.
#[derive(Clone, Copy, Debug)]
enum Heard {
    Moved,
    /// A release, and whether the window hovered then.
    Released {
        hovered: bool,
    },
    Left,
    /// A file drag's exit, which macOS also sends after a drop.
    DragLeft,
}

impl Pointer {
    fn after(self, heard: Heard) -> Self {
        match heard {
            Heard::Moved => Self {
                heard: true,
                inside: true,
                released: false,
                dropped: false,
            },
            Heard::Released { hovered } => Self {
                released: true,
                dropped: !hovered,
                ..self
            },
            Heard::Left => Self {
                heard: true,
                inside: false,
                dropped: false,
                ..self
            },
            // A drop is a release, and leaves the pointer inside.
            Heard::DragLeft => Self {
                heard: true,
                inside: self.inside && self.released,
                ..self
            },
        }
    }
}

thread_local! {
    /// Outlives each bar, so a new bar knows it.
    static POINTER: Cell<Pointer> = const {
        Cell::new(Pointer { heard: false, inside: false, released: false, dropped: false })
    };
}

/// Whether the pointer is in the window, on Windows' rule or the others'.
fn present(pointer: Pointer, windows: bool, hovered: bool, dragging: bool) -> bool {
    if !pointer.heard {
        // Unheard of: the window's own hover, on macOS its activation.
        return hovered;
    }
    // Windows sends no exit; an OLE drop's moves set no hover.
    pointer.inside && (!windows || hovered || dragging || pointer.dropped)
}

/// Whether the pointer is in this window now.
fn here(window: &Window, cx: &App) -> bool {
    present(
        POINTER.get(),
        cfg!(windows),
        window.is_window_hovered(),
        cx.has_active_drag(),
    )
}

/// Whether the thumb draws wide in a frame.
fn wide(held: bool, present: bool, pointed: bool) -> bool {
    held || (present && pointed)
}

/// Whether this frame's bar holds the pointer; keyboard modality hides hover.
fn over(hitbox: &Hitbox, window: &Window) -> bool {
    if window.last_input_was_keyboard() {
        hitbox.should_handle_scroll(window)
    } else {
        hitbox.is_hovered(window)
    }
}

/// Follows the pointer into and out of the window, whether a bar draws or not.
pub(super) fn watch(view: EntityId) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, cx| {
            let was = here(window, cx);
            let hear = move |heard: Heard, window: &Window, cx: &mut App| {
                let before = POINTER.get();
                POINTER.set(before.after(heard));
                let now = POINTER.get();
                if before.inside != now.inside {
                    log::trace!("scrollbar: the pointer in the window: {}", now.inside);
                }
                if before.dropped != now.dropped {
                    log::trace!("scrollbar: released without hover: {}", now.dropped);
                }
                if here(window, cx) != was {
                    cx.notify(view);
                }
            };
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    hear(Heard::Moved, window, cx);
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    let hovered = window.is_window_hovered();
                    hear(Heard::Released { hovered }, window, cx);
                }
            });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    hear(Heard::Left, window, cx);
                }
            });
            window.on_mouse_event(move |event: &FileDropEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && matches!(event, FileDropEvent::Exited) {
                    hear(Heard::DragLeft, window, cx);
                }
            });
        },
    )
    .absolute()
}

/// The bar along the view's right edge, over the padding there; none without history, as on the alternate screen.
pub(super) fn bar(
    span: Span,
    window: &mut Window,
    cx: &mut Context<TerminalView>,
) -> Option<AnyElement> {
    if span.history == 0 {
        return None;
    }
    let owner = cx.entity_id();
    let theme = cx.theme();
    let rem = window.rem_size();
    let thickness = theme.scrollbar_thickness().to_pixels(rem);
    let (track, thin) = (theme.scrollbar_track().to_pixels(rem), thickness / 3.0);
    let min_thumb = theme.scrollbar_min_thumb().to_pixels(rem);
    let (idle, busy) = (theme.colors.fg.opacity(0.22), theme.colors.fg.opacity(0.42));
    let ratio = span.ratio();
    // The room above and below the thumb shares what it leaves as the view stands.
    let (mut above, mut below) = (div(), div());
    above.style().flex_grow = Some(ratio);
    below.style().flex_grow = Some(1.0 - ratio);
    let drag = ThumbDrag {
        owner,
        from: ratio,
        anchor: Rc::default(),
        held: Cell::new(false),
    };
    // The thumb takes presses across the track's width.
    let thumb_box = div()
        .id("thumb")
        .w_full()
        .h(relative(span.share()))
        .min_h(min_thumb)
        .flex_shrink_0()
        .on_drag(drag, |drag, _, _, cx| {
            drag.held.set(true);
            HELD.set(Some(drag.owner));
            cx.new(|_| EmptyView)
        });
    // Painted by this frame's hit test, so layout moves it.
    let line = canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            let pointed = over(&hitbox, window);
            let wide = wide(HELD.get() == Some(owner), here(window, cx), pointed);
            let (top, length) = thumb(span, bounds.size.height, min_thumb);
            let width = if wide { thickness } else { thin };
            let origin = point(bounds.right() - thin - width, bounds.top() + top);
            let quad = fill(
                Bounds::new(origin, size(width, length)),
                if wide { busy } else { idle },
            );
            window.paint_quad(quad.corner_radii(width / 2.0));
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && over(&hitbox, window) != pointed {
                    cx.notify(owner);
                }
            });
        },
    )
    .absolute()
    .inset_0();
    let bar = div()
        .id("scrollbar")
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .w(track)
        .flex()
        .flex_col()
        .occlude()
        // It covers the grid, so it gives its terminal the keys.
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, _, window, cx| window.focus(&view.focus, cx)),
        )
        .on_drag_move(cx.listener(TerminalView::drag_thumb))
        .child(line)
        .child(above)
        .child(thumb_box)
        .child(below);
    Some(bar.into_any_element())
}

impl TerminalView {
    /// Scrolls the history after the thumb, along its track's bounds.
    fn drag_thumb(
        &mut self,
        event: &DragMoveEvent<ThumbDrag>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let drag = event.drag(cx);
        if drag.owner != cx.entity_id() {
            return;
        }
        let min_thumb = cx
            .theme()
            .scrollbar_min_thumb()
            .to_pixels(window.rem_size());
        let mut term = self.pty.term.lock();
        let span = Span::of(&term);
        let height = event.bounds.size.height;
        let travel = height - thumb(span, height, min_thumb).1;
        if span.history == 0 || travel <= Pixels::ZERO {
            return;
        }
        let along = event.event.position.y - event.bounds.origin.y;
        let anchor = drag.anchor.get().unwrap_or(along);
        drag.anchor.set(Some(anchor));
        let offset = span.offset_at(drag.from + (along - anchor) / travel);
        let delta = offset as i32 - span.offset as i32;
        if delta != 0 {
            term.scroll_display(Scroll::Delta(delta));
            drop(term);
            log::trace!(
                "terminal {}: the scrollbar shows {offset} lines up",
                self.pty.pid
            );
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(heard: &[Heard]) -> Pointer {
        heard
            .iter()
            .fold(Pointer::default(), |pointer, heard| pointer.after(*heard))
    }

    #[test]
    fn the_thumb_stands_where_the_view_stands_in_the_history() {
        let span = |offset| Span {
            history: 300,
            screen: 100,
            offset,
        };
        assert_eq!(span(0).share(), 0.25, "a screen of four");
        assert_eq!(span(0).ratio(), 1.0, "at the bottom");
        assert_eq!(span(300).ratio(), 0.0, "at the top");
        assert_eq!(span(150).ratio(), 0.5);
        assert_eq!(
            span(0).offset_at(0.0),
            300,
            "the thumb at the top shows the oldest lines"
        );
        assert_eq!(span(0).offset_at(1.0), 0);
        assert_eq!(span(0).offset_at(0.5), 150);
        assert_eq!(span(0).offset_at(-0.2), 300, "past the track's ends");
        assert_eq!(span(0).offset_at(1.3), 0);
    }

    #[test]
    fn the_thumb_keeps_its_least_length_inside_the_track() {
        let span = |history, offset| Span {
            history,
            screen: 100,
            offset,
        };
        let (px, min) = (gpui::px, gpui::px(20.0));
        assert_eq!(thumb(span(300, 0), px(400.0), min), (px(300.0), px(100.0)));
        assert_eq!(thumb(span(300, 300), px(400.0), min), (px(0.0), px(100.0)));
        assert_eq!(
            thumb(span(300, 150), px(400.0), min),
            (px(150.0), px(100.0))
        );
        assert_eq!(
            thumb(span(9900, 0), px(400.0), min),
            (px(380.0), px(20.0)),
            "a long history"
        );
        assert_eq!(
            thumb(span(9900, 0), px(10.0), min),
            (px(0.0), px(10.0)),
            "a track shorter than the least thumb"
        );
    }

    #[test]
    fn the_pointer_stays_inside_after_a_drop_and_leaves_with_a_drag() {
        const RELEASED: Heard = Heard::Released { hovered: true };
        let at = |heard: &[Heard]| after(heard).inside;
        assert!(!at(&[]), "unheard of");
        assert!(at(&[Heard::Moved]));
        assert!(!at(&[Heard::Moved, Heard::Left]));
        assert!(at(&[Heard::Moved, Heard::Left, Heard::Moved]));
        assert!(
            at(&[Heard::Moved, RELEASED, Heard::DragLeft]),
            "a dropped file's exit"
        );
        assert!(
            !at(&[Heard::Moved, RELEASED, Heard::Moved, Heard::DragLeft]),
            "a file drag that left after a click"
        );
        assert!(
            !at(&[Heard::Moved, Heard::DragLeft]),
            "a file drag that left"
        );
        assert!(
            !at(&[Heard::Left, RELEASED, Heard::DragLeft]),
            "a release outside brings nothing in"
        );
    }

    #[test]
    fn windows_keeps_a_dropped_file_s_pointer_on_the_track_wide() {
        // The paint's choice on Windows' rule, the track hit.
        let paint = |heard: &[Heard], hovered, dragging| {
            wide(false, present(after(heard), true, hovered, dragging), true)
        };
        let drop = [Heard::Moved, Heard::Released { hovered: false }];
        assert!(paint(&[Heard::Moved], false, true), "an OLE drag over it");
        assert!(paint(&drop, false, false), "dropped, no hover set");
        assert!(
            paint(&[drop[0], drop[1], Heard::Moved], true, false),
            "then a move of the mouse's own"
        );
        assert!(
            !paint(&[drop[0], drop[1], Heard::Moved], false, false),
            "which then left the window"
        );
        let click = [Heard::Moved, Heard::Released { hovered: true }];
        assert!(paint(&click, true, false), "a click on the track");
        assert!(!paint(&click, false, false), "left after the click");
        assert!(
            !wide(false, present(after(&drop), true, false, false), false),
            "dropped off the track"
        );
        assert!(
            !wide(false, present(after(&click), false, false, false), false),
            "elsewhere, off the track"
        );
    }

    #[test]
    fn a_pointer_unheard_of_is_where_the_window_s_hover_says() {
        let unheard = Pointer::default();
        for windows in [false, true] {
            assert!(present(unheard, windows, true, false), "hovered");
            assert!(!present(unheard, windows, false, false), "not hovered");
            assert!(wide(false, present(unheard, windows, true, false), true));
            assert!(!wide(false, present(unheard, windows, true, false), false));
        }
        let clicked = unheard.after(Heard::Released { hovered: true });
        assert!(
            present(clicked, false, true, false),
            "a click tells no move"
        );
        let left = unheard.after(Heard::Left);
        assert!(!present(left, false, true, false), "an exit is heard");
        assert!(wide(true, false, false), "a held thumb, wherever");
    }

    #[test]
    fn a_thumb_stays_held_until_its_started_drag_goes() {
        let drag = |held| ThumbDrag {
            owner: EntityId::from(7u64),
            from: 1.0,
            anchor: Rc::default(),
            held: Cell::new(held),
        };
        HELD.set(Some(EntityId::from(7u64)));
        drop(drag(false));
        assert_eq!(
            HELD.get(),
            Some(EntityId::from(7u64)),
            "a drawn bar's value"
        );
        drop(drag(true));
        assert_eq!(HELD.get(), None, "the drag ended");
    }
}
