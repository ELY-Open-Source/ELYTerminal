//! The main window sized to a count of cells once the shown pane lays out.

use std::time::{Duration, Instant};

use gpui::{App, Pixels, Size, Window, size};

/// How long the window may take to settle at the cells asked.
const SETTLE: Duration = Duration::from_secs(2);

/// The cells a terminal's window is sized to, while it settles.
pub(super) struct Opening {
    cells: (u16, u16),
    since: Option<Instant>,
    /// The grid when the last resize was asked, so one in flight is not asked again.
    asked: Option<Size<Pixels>>,
}

impl Opening {
    pub(super) fn new(cells: (u16, u16)) -> Self {
        Self {
            cells,
            since: None,
            asked: None,
        }
    }
}

/// Resizes the window until a grid of `grid` holds the cells asked, or it settles short.
pub(super) fn follow(
    opening: &mut Option<Opening>,
    grid: Size<Pixels>,
    cell: Size<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(asked) = opening else { return };
    let (columns, rows) = asked.cells;
    let fits = (
        (grid.width / cell.width).floor() as u16,
        (grid.height / cell.height).floor() as u16,
    );
    if fits == asked.cells {
        log::info!("app: the shown pane holds {columns} by {rows} cells");
        *opening = None;
        return;
    }
    if asked.since.get_or_insert_with(Instant::now).elapsed() > SETTLE {
        log::warn!(
            "app: the shown pane holds {} by {} cells, not {columns} by {rows}; the system kept its size",
            fits.0,
            fits.1
        );
        *opening = None;
        return;
    }
    if asked.asked == Some(grid) {
        return;
    }
    let viewport = window.viewport_size();
    let room = window.display(cx).map(|display| {
        let (outer, area) = (window.bounds(), display.visible_bounds());
        size(
            area.right() - outer.left() - (outer.size.width - viewport.width),
            area.bottom() - outer.top() - (outer.size.height - viewport.height),
        )
    });
    let to = within(sized(viewport, grid, cell, asked.cells), room);
    let near = |a: Pixels, b: Pixels| (a - b).abs() < gpui::px(1.);
    if near(to.width, viewport.width) && near(to.height, viewport.height) {
        log::warn!(
            "app: the screen holds {} by {} cells, not {columns} by {rows}",
            fits.0,
            fits.1
        );
        *opening = None;
        return;
    }
    asked.asked = Some(grid);
    log::info!("app: the window resizes to {to:?} for {columns} by {rows} cells");
    window.defer(cx, move |window, _| window.resize(to));
}

/// `want`, each side no larger than `room` where that is known.
fn within(want: Size<Pixels>, room: Option<Size<Pixels>>) -> Size<Pixels> {
    room.map_or(want, |room| {
        size(want.width.min(room.width), want.height.min(room.height))
    })
}

/// The viewport whose grid, now `grid`, holds `cells` with half a cell to spare.
fn sized(
    viewport: Size<Pixels>,
    grid: Size<Pixels>,
    cell: Size<Pixels>,
    cells: (u16, u16),
) -> Size<Pixels> {
    let want = size(
        cell.width * (f32::from(cells.0) + 0.5),
        cell.height * (f32::from(cells.1) + 0.5),
    );
    size(
        viewport.width + want.width - grid.width,
        viewport.height + want.height - grid.height,
    )
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::*;

    #[test]
    fn the_grid_after_the_resize_holds_the_cells_asked() {
        for (width, height) in [(7.8, 17.0), (8.4, 19.5), (10.0, 23.0)] {
            let cell = size(px(width), px(height));
            for grid in [size(px(300.), px(200.)), size(px(1013.7), px(681.3))] {
                let viewport = grid + size(px(520.), px(55.));
                for cells in [(20, 5), (80, 24), (132, 43), (500, 200)] {
                    let to = sized(viewport, grid, cell, cells);
                    let held = to - (viewport - grid);
                    let fits = (
                        (held.width / cell.width).floor() as u16,
                        (held.height / cell.height).floor() as u16,
                    );
                    assert_eq!(fits, cells, "{cell:?} {grid:?}");
                }
            }
        }
    }

    #[test]
    fn a_size_past_the_screen_is_held_to_it() {
        let want = size(px(3000.), px(500.));
        assert_eq!(within(want, None), want);
        assert_eq!(
            within(want, Some(size(px(1800.), px(1000.)))),
            size(px(1800.), px(500.))
        );
    }
}
