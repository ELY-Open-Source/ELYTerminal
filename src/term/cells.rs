//! The main window sized to a count of cells at its first layout.

use gpui::{App, Pixels, Size, Window, size};

/// Resizes the window so a grid of `grid` holds `cells` of `cell`, once the frame ends.
pub(super) fn open_at(
    cells: (u16, u16),
    grid: Size<Pixels>,
    cell: Size<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let to = sized(window.viewport_size(), grid, cell, cells);
    log::info!(
        "app: the window opens at {} by {} cells, {to:?}",
        cells.0,
        cells.1
    );
    window.defer(cx, move |window, _| window.resize(to));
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
}
