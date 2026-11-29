//! The terminal's scrollbar: a thumb over the history, thin at rest and Ely's own width under the pointer or a drag, that a drag moves through it, whatever the wheel is bound to.

use std::{cell::Cell, rc::Rc};

use alacritty_terminal::{
    grid::{Dimensions, Scroll},
    term::Term,
};
use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    AnyElement, App, AppContext as _, Context, DispatchPhase, DragMoveEvent, ElementId, EmptyView,
    Entity, EntityId, FileDropEvent, HitboxBehavior, HoverListenerMode, InteractiveElement,
    IntoElement, MouseButton, MouseExitEvent, MouseMoveEvent, ParentElement, Pixels,
    StatefulInteractiveElement, Styled, Window, canvas, div, relative,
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
    // Lives while its bar draws, so a bar drawn again starts outside.
    let key = ElementId::NamedInteger("scrollbar-over".into(), owner.as_u64());
    let over = window.use_keyed_state(key, cx, |_, _| Over::default());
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
        owner: cx.entity_id(),
        from: ratio,
        anchor: Rc::default(),
        held: Cell::new(false),
    };
    // Windows sends no mouse exit, only the window's hover change, which a file drag leaves as it was.
    let dragging = cx.has_active_drag();
    let present = !cfg!(windows) || window.is_window_hovered() || dragging;
    let seen = over.read(cx);
    let pointed = if dragging { seen.dragged } else { seen.hovered };
    let wide = HELD.get() == Some(owner) || (seen.inside && present && pointed);
    let line = div()
        .w(if wide { thickness } else { thin })
        .h_full()
        .rounded_full()
        .bg(if wide { busy } else { idle });
    // The thumb takes presses across the track, whatever width it draws.
    let thumb = div()
        .id("thumb")
        .w_full()
        .h(relative(span.share()))
        .min_h(min_thumb)
        .flex_shrink_0()
        .flex()
        .justify_end()
        .child(line)
        .on_drag(drag, |drag, _, _, cx| {
            drag.held.set(true);
            HELD.set(Some(drag.owner));
            cx.new(|_| EmptyView)
        });
    let bar = div()
        .id("scrollbar")
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .w(track)
        .pr(thin)
        .flex()
        .flex_col()
        .occlude()
        // It covers the grid, so it gives its terminal the keys.
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, _, window, cx| window.focus(&view.focus, cx)),
        )
        .on_drag_move(cx.listener(TerminalView::drag_thumb))
        // gpui tests this at every frame, so it follows the layout and what lies in front.
        .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
        .on_hover({
            let over = over.clone();
            move |hovered, _, cx| set(&over, cx, |over| over.hovered = *hovered)
        })
        .child(watch(over))
        .child(above)
        .child(thumb)
        .child(below);
    Some(bar.into_any_element())
}

/// What the bar knows of the pointer: in the window, over the bar as gpui tests it, and over it during a drag, which gpui hides.
#[derive(Default)]
struct Over {
    inside: bool,
    hovered: bool,
    dragged: bool,
}

/// Changes the bar's `Over`, drawing its view again when it changes.
fn set(over: &Entity<Over>, cx: &mut App, change: impl FnOnce(&mut Over)) {
    over.update(cx, |over, cx| {
        let was = (over.inside, over.hovered, over.dragged);
        change(over);
        if was != (over.inside, over.hovered, over.dragged) {
            cx.notify();
        }
    })
}

/// The pointer left the window; gpui's own hover stays as gpui last told it, since it tells only changes.
fn leave(over: &mut Over) {
    over.inside = false;
    over.dragged = false;
}

/// Follows the pointer into and out of the window, and over the bar during a drag, ahead of whatever is drawn in front.
fn watch(over: Entity<Over>) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let moved = over.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    // A file drag's moves keep the keyboard's modality, which hides hover.
                    let at = hitbox.bounds.contains(&event.position);
                    let dragged =
                        hitbox.is_hovered(window) || (window.last_input_was_keyboard() && at);
                    set(&moved, cx, |over| {
                        over.inside = true;
                        over.dragged = dragged;
                    });
                }
            });
            let exited = over.clone();
            window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    set(&exited, cx, leave);
                }
            });
            window.on_mouse_event(move |event: &FileDropEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && matches!(event, FileDropEvent::Exited) {
                    set(&over, cx, leave);
                }
            });
        },
    )
    .absolute()
    .size_full()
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
        let travel = height - (height * span.share()).max(min_thumb).min(height);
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
