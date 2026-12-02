//! Where along the pane's edge Ely stands.

use gpui::{App, Bounds, Pixels, Window};

use super::{Edge, HEAD, Pet, ROOM, WIDTH, pane, wayland};
use crate::workspace::wallpaper;

/// Where on `edge` she stands: `at`, held within its span.
pub(super) fn left(pane: Bounds<Pixels>, edge: Edge, at: f32) -> f32 {
    within(span(pane, edge, wallpaper::terminal()), at)
}

/// Whether `points` cover whole device pixels at `scale`, which Wayland counts in 120ths.
pub(super) fn whole(points: u32, scale: f32) -> bool {
    let parts = (scale * 120.0).round() as u32;
    (points * parts).is_multiple_of(120)
}

/// The fewest whole points, `least` or more, that cover whole device pixels: a scale counts in 120ths, so 120 points always do.
pub(super) fn up(least: f32, scale: f32) -> f32 {
    let first = least.ceil() as u32;
    let found = (first..first + 120).find(|points| whole(*points, scale));
    found.expect("120 points in a row hold a whole one") as f32
}

/// The most whole points, `most` or fewer, that cover whole device pixels.
pub(super) fn down(most: f32, scale: f32) -> f32 {
    let found = (0..=most.floor() as u32)
        .rev()
        .find(|points| whole(*points, scale));
    found.expect("no points cover no pixels") as f32
}

/// Where she shows on `main`: on Wayland the whole-pixel step in her span nearest `left`, else `left` itself.
pub(super) fn shown(main: &Window, edge: Edge, at: f32) -> f32 {
    let pane = pane(main);
    let span = span(pane, edge, wallpaper::terminal());
    let at = within(span, at);
    match wayland(main) {
        true => step(span, at, main.scale_factor()),
        false => at,
    }
}

/// The whole-pixel step in `span` nearest `at`, else the whole point nearest it there, as gpui truncates.
pub(super) fn step((from, to): (f32, f32), at: f32, scale: f32) -> f32 {
    let fits = |x: &f32| (from..=to - WIDTH).contains(x);
    let near = |x: f32| (x - at).abs();
    [down(at, scale), up(at, scale)]
        .into_iter()
        .filter(fits)
        .min_by(|a, b| near(*a).total_cmp(&near(*b)))
        .unwrap_or_else(|| at.round().min((to - WIDTH).floor()).max(from.ceil()))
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

/// A drag's last pointer and place, moved by the pointer at its scale.
pub(super) fn moved((last, at): (f32, f32), (x, unit): (f32, f32)) -> (f32, f32) {
    (x, at + (x - last) / unit)
}
