//! Where along the pane's edge Ely stands.

use gpui::{App, Bounds, Pixels};

use super::{Edge, HEAD, Pet, ROOM, WIDTH};
use crate::workspace::wallpaper;

/// Where on `edge` she stands: `at`, held within its span.
pub(super) fn left(pane: Bounds<Pixels>, edge: Edge, at: f32) -> f32 {
    within(span(pane, edge, wallpaper::terminal()), at)
}

/// `at` with her box inside the span, else its start.
pub(super) fn within((from, to): (f32, f32), at: f32) -> f32 {
    at.min(to - WIDTH).max(from)
}

/// Her span: the terminal column's on the bottom edge.
pub(super) fn span(pane: Bounds<Pixels>, edge: Edge, body: Option<Bounds<Pixels>>) -> (f32, f32) {
    let whole = (0.0, f32::from(pane.size.width));
    match (edge, body) {
        (Edge::Bottom, Some(body)) => (
            f32::from(body.left() - pane.left()).max(whole.0),
            f32::from(body.right() - pane.left()).min(whole.1),
        ),
        _ => whole,
    }
}

/// The edge she stands on with `room` points free above the pane, up to the top of the work area of the main window's display.
pub(super) fn edge(room: f32) -> Edge {
    if room >= HEAD + ROOM {
        Edge::Top
    } else {
        Edge::Bottom
    }
}

impl Pet {
    /// Stands her again once the terminal's column moves.
    pub(super) fn keep_clear(&mut self, cx: &mut App) {
        let body = wallpaper::terminal();
        if body == self.body {
            return;
        }
        self.body = body;
        let main = self.main;
        if let Err(error) = main.update(cx, |_, main, _| self.place(main)) {
            log::debug!("pet: the main window does not read: {error:#}");
        }
    }
}
