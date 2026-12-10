//! The main window sized to a count of cells once the shown pane lays out.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use gpui::{App, Context, Pixels, Size, Window, px, size};

use super::view::TerminalView;
use crate::settings::WINDOW;

/// How long the window may take to settle at the cells asked.
const SETTLE: Duration = Duration::from_secs(2);

/// How many times a window put back to its size before the ask is asked again.
const AGAIN: u8 = 3;

/// The count of arms, so each timer ends only its own.
static ARMS: AtomicU64 = AtomicU64::new(0);

/// The cells a terminal's window is sized to, while it settles.
pub(super) struct Opening {
    arm: u64,
    cells: (u16, u16),
    fits: (u16, u16),
    /// The viewport last asked.
    asked: Option<Size<Pixels>>,
    /// The viewport and grid where the grid last moved, each side apart.
    moved: Option<(Size<Pixels>, Size<Pixels>)>,
    /// The viewport before the first ask.
    from: Option<Size<Pixels>>,
    /// Whether the grid held the cells, and whether it then went back short.
    held: bool,
    short: bool,
    again: u8,
}

impl Opening {
    /// Arms `view`, which gives up once `SETTLE` passes unless armed again.
    pub(super) fn arm(cells: (u16, u16), cx: &mut Context<TerminalView>) -> Self {
        let arm = ARMS.fetch_add(1, Ordering::Relaxed) + 1;
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(SETTLE).await;
            view.update(cx, |view, _| settle(&mut view.opening, arm))
        })
        .detach();
        Self {
            arm,
            ..Self::new(cells)
        }
    }

    fn new(cells: (u16, u16)) -> Self {
        Self {
            arm: 0,
            cells,
            fits: (0, 0),
            asked: None,
            moved: None,
            from: None,
            held: false,
            short: false,
            again: 0,
        }
    }
}

/// Ends `opening` if it is still the arm `arm`, warning when it settled short.
fn settle(opening: &mut Option<Opening>, arm: u64) {
    if opening.as_ref().is_none_or(|opening| opening.arm != arm) {
        return;
    }
    if let Some(opening) = opening.take()
        && opening.fits != opening.cells
    {
        let (fits, (columns, rows)) = (opening.fits, opening.cells);
        log::warn!(
            "app: the shown pane holds {} by {} cells, not {columns} by {rows}; the system kept its size",
            fits.0,
            fits.1
        );
    }
}

/// What the window does next at a layout.
#[derive(Debug, PartialEq)]
enum Step {
    Fits,
    Wait,
    Ask(Size<Pixels>),
    /// The window went back to its size before the ask, so it asks again.
    Again(Size<Pixels>),
    /// It ends short; the words say what holds it.
    Held(&'static str),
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
    if window.is_maximized() || window.is_fullscreen() {
        let after = if asked.held {
            ", after it held them"
        } else {
            ""
        };
        log::info!(
            "app: the window is maximized or full screen, not sized to {columns} by {rows} cells{after}"
        );
        *opening = None;
        return;
    }
    let viewport = window.viewport_size();
    // The compositor places a Wayland window, so its origin tells nothing.
    let placed = !crate::pet::wayland(window);
    let room = window.display(cx).filter(|_| placed).map(|display| {
        let (outer, area) = (window.bounds(), display.visible_bounds());
        size(
            area.right() - outer.left() - (outer.size.width - viewport.width),
            area.bottom() - outer.top() - (outer.size.height - viewport.height),
        )
    });
    match step(asked, viewport, grid, cell, room, window.scale_factor()) {
        Step::Wait => {}
        Step::Fits => log::info!("app: the shown pane holds {columns} by {rows} cells"),
        Step::Held(by) => {
            let fits = asked.fits;
            log::warn!(
                "app: {by} holds {} by {} cells, not {columns} by {rows}",
                fits.0,
                fits.1
            );
            *opening = None;
        }
        Step::Ask(to) => {
            log::info!("app: the window resizes to {to:?} for {columns} by {rows} cells");
            window.defer(cx, move |window, _| window.resize(to));
        }
        Step::Again(to) => {
            log::warn!(
                "app: the window went back to {viewport:?}; it resizes to {to:?} again for {columns} by {rows} cells"
            );
            window.defer(cx, move |window, _| window.resize(to));
        }
    }
}

/// The next step for `opening` at a layout of `grid` in `viewport`, at `scale`.
fn step(
    opening: &mut Opening,
    viewport: Size<Pixels>,
    grid: Size<Pixels>,
    cell: Size<Pixels>,
    room: Option<Size<Pixels>>,
    scale: f32,
) -> Step {
    opening.fits = (
        (grid.width / cell.width).floor() as u16,
        (grid.height / cell.height).floor() as u16,
    );
    let fits = opening.fits == opening.cells;
    if opening.held {
        return match (fits, opening.from.zip(opening.asked)) {
            (true, _) if opening.short => {
                opening.short = false;
                Step::Fits
            }
            (false, Some((from, to)))
                if !opening.short
                    && near(viewport.width, from.width)
                    && near(viewport.height, from.height) =>
            {
                if opening.again == AGAIN {
                    return Step::Held("the system");
                }
                (opening.again, opening.short) = (opening.again + 1, true);
                Step::Again(to)
            }
            _ => Step::Wait,
        };
    }
    if fits {
        opening.held = true;
        return Step::Fits;
    }
    if let Some(to) = opening.asked
        && (!near(viewport.width, to.width) || !near(viewport.height, to.height))
    {
        return Step::Wait;
    }
    let device = 1. / scale;
    let moved = opening.moved.get_or_insert((viewport, grid));
    // Each grid edge snaps apart; two device pixels pass.
    let held = |at: &mut Pixels, was: &mut Pixels, viewport: Pixels, grid: Pixels| {
        if (*was - grid).abs() >= px(0.01) {
            (*at, *was) = (viewport, grid);
            return false;
        }
        *at - viewport >= px(2. * device * (viewport / grid))
    };
    let (at, was) = moved;
    let across = held(&mut at.width, &mut was.width, viewport.width, grid.width);
    let down = held(
        &mut at.height,
        &mut was.height,
        viewport.height,
        grid.height,
    );
    if across || down {
        return Step::Held("the layout");
    }
    let want = sized(viewport, grid, cell, opening.cells);
    let clamped = within(want, room);
    // 16384 device pixels, the settings' largest and a common texture limit.
    let (least, most) = (px(*WINDOW.start()), px(*WINDOW.end() * device.min(1.)));
    let to = size(
        clamped.width.clamp(least, most),
        clamped.height.clamp(least, most),
    );
    if near(to.width, viewport.width) && near(to.height, viewport.height) {
        return Step::Held(if to.width > clamped.width || to.height > clamped.height {
            "the least window"
        } else if to != clamped {
            "the largest window"
        } else {
            "the screen"
        });
    }
    opening.from.get_or_insert(viewport);
    opening.asked = Some(to);
    Step::Ask(to)
}

/// Whether two lengths lie within a pixel.
fn near(a: Pixels, b: Pixels) -> bool {
    (a - b).abs() < px(1.)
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
    use super::*;

    #[test]
    fn a_timer_ends_only_its_own_arm() {
        let mut opening = Some(Opening {
            arm: 2,
            ..Opening::new((120, 30))
        });
        settle(&mut opening, 1);
        assert!(opening.is_some());
        settle(&mut opening, 2);
        assert!(opening.is_none());
    }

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

    fn steps(
        opening: &mut Opening,
        viewport: Size<Pixels>,
        grid: Size<Pixels>,
        room: Option<Size<Pixels>>,
    ) -> Step {
        step(opening, viewport, grid, size(px(10.), px(20.)), room, 1.)
    }

    #[test]
    fn a_window_put_back_after_it_fits_asks_again() {
        // #137 on KWin: the grid held 120 by 30, then `stty size` read 24 79.
        let mut opening = Opening::new((120, 30));
        let (from, grid) = (size(px(960.), px(540.)), size(px(800.), px(480.)));
        let Step::Ask(to) = steps(&mut opening, from, grid, None) else {
            panic!("asks");
        };
        let held = size(px(1205.), px(610.));
        assert_eq!(steps(&mut opening, to, held, None), Step::Fits);
        assert_eq!(steps(&mut opening, to, held, None), Step::Wait);
        assert_eq!(steps(&mut opening, from, grid, None), Step::Again(to));
        assert_eq!(steps(&mut opening, to, held, None), Step::Fits);
    }

    #[test]
    fn a_layout_before_the_second_ask_lands_waits() {
        let mut opening = Opening::new((120, 30));
        let (from, grid) = (size(px(960.), px(540.)), size(px(800.), px(480.)));
        let Step::Ask(to) = steps(&mut opening, from, grid, None) else {
            panic!("asks");
        };
        let held = size(px(1205.), px(610.));
        assert_eq!(steps(&mut opening, to, held, None), Step::Fits);
        assert_eq!(steps(&mut opening, from, grid, None), Step::Again(to));
        for _ in 0..=AGAIN {
            assert_eq!(steps(&mut opening, from, grid, None), Step::Wait);
        }
        assert_eq!(steps(&mut opening, to, held, None), Step::Fits);
        assert_eq!(steps(&mut opening, from, grid, None), Step::Again(to));
    }

    #[test]
    fn a_window_put_back_each_time_ends() {
        let mut opening = Opening::new((120, 30));
        let (from, grid) = (size(px(960.), px(540.)), size(px(800.), px(480.)));
        let Step::Ask(to) = steps(&mut opening, from, grid, None) else {
            panic!("asks");
        };
        let held = size(px(1205.), px(610.));
        assert_eq!(steps(&mut opening, to, held, None), Step::Fits);
        for _ in 0..AGAIN {
            assert_eq!(steps(&mut opening, from, grid, None), Step::Again(to));
            assert_eq!(steps(&mut opening, to, held, None), Step::Fits);
        }
        assert_eq!(
            steps(&mut opening, from, grid, None),
            Step::Held("the system")
        );
    }

    #[test]
    fn a_drag_after_it_fits_asks_nothing() {
        let mut opening = Opening::new((120, 30));
        let (from, grid) = (size(px(960.), px(540.)), size(px(800.), px(480.)));
        let Step::Ask(to) = steps(&mut opening, from, grid, None) else {
            panic!("asks");
        };
        assert_eq!(
            steps(&mut opening, to, size(px(1205.), px(610.)), None),
            Step::Fits
        );
        let dragged = size(px(1100.), px(600.));
        assert_eq!(
            steps(&mut opening, dragged, size(px(940.), px(540.)), None),
            Step::Wait
        );
    }

    #[test]
    fn squeezed_columns_ask_again_until_it_fits() {
        let mut opening = Opening::new((100, 30));
        let to = size(px(1005.), px(610.));
        let first = steps(
            &mut opening,
            size(px(800.), px(500.)),
            size(px(600.), px(490.)),
            None,
        );
        assert_eq!(first, Step::Ask(size(px(1205.), px(620.))));
        let (viewport, grid) = (size(px(1205.), px(620.)), size(px(900.), px(610.)));
        assert_eq!(
            steps(&mut opening, viewport, grid, None),
            Step::Ask(size(px(1310.), px(620.)))
        );
        let (viewport, grid) = (size(px(1310.), px(620.)), to);
        assert_eq!(steps(&mut opening, viewport, grid, None), Step::Fits);
    }

    #[test]
    fn a_shrink_the_layout_refuses_ends() {
        let mut opening = Opening::new((20, 5));
        let grid = size(px(400.), px(110.));
        let viewport = size(px(900.), px(120.));
        let Step::Ask(to) = steps(&mut opening, viewport, grid, None) else {
            panic!("asks");
        };
        assert_eq!(
            steps(&mut opening, size(px(1.), px(1.)), grid, None),
            Step::Wait
        );
        assert_eq!(
            steps(&mut opening, to, grid, None),
            Step::Held("the layout")
        );
    }

    #[test]
    fn a_tiny_cell_floors_at_the_least_window() {
        let mut opening = Opening::new((100, 5));
        let cell = size(px(3.6), px(6.));
        let viewport = size(px(400.), px(100.));
        let grid = viewport;
        let to = match step(&mut opening, viewport, grid, cell, None, 1.) {
            Step::Ask(to) => to,
            other => panic!("{other:?}"),
        };
        assert_eq!(to.height, px(100.));
        let grid = size(px(361.8), px(100.));
        assert_eq!(
            step(&mut opening, to, grid, cell, None, 1.),
            Step::Held("the least window")
        );
    }

    #[test]
    fn a_split_s_subpixel_shrink_asks_again() {
        let mut opening = Opening::new((20, 5));
        let cell = size(px(8.), px(20.));
        let viewport = size(px(1348.), px(120.));
        let grid = size(px(168.5), px(110.));
        let Step::Ask(to) = step(&mut opening, viewport, grid, cell, None, 1.) else {
            panic!("asks");
        };
        let grid = size(px(168.), px(110.));
        assert!(matches!(
            step(&mut opening, to, grid, cell, None, 1.),
            Step::Ask(_)
        ));
    }

    #[test]
    fn a_snapped_grid_asks_again_until_it_moves() {
        let mut opening = Opening::new((20, 5));
        let cell = size(px(8.), px(20.));
        let grid = size(px(168.), px(110.));
        let first = step(
            &mut opening,
            size(px(1381.), px(120.)),
            grid,
            cell,
            None,
            1.,
        );
        assert_eq!(first, Step::Ask(size(px(1377.), px(120.))));
        let again = step(
            &mut opening,
            size(px(1377.), px(120.)),
            grid,
            cell,
            None,
            1.,
        );
        assert_eq!(again, Step::Ask(size(px(1373.), px(120.))));
        let grid = size(px(167.), px(110.));
        let viewport = size(px(1373.), px(120.));
        assert_eq!(
            step(&mut opening, viewport, grid, cell, None, 1.),
            Step::Fits
        );
    }

    #[test]
    fn a_split_snapped_on_both_edges_shrinks_on() {
        // Review 5's three panes, a grid snapped on both edges.
        let mut opening = Opening::new((20, 5));
        let grid = size(px(210.), px(110.));
        let first = steps(&mut opening, size(px(880.), px(120.)), grid, None);
        assert_eq!(first, Step::Ask(size(px(875.), px(120.))));
        let again = steps(&mut opening, size(px(875.), px(120.)), grid, None);
        assert_eq!(again, Step::Ask(size(px(870.), px(120.))));
        let grid = size(px(208.), px(110.));
        assert_eq!(
            steps(&mut opening, size(px(870.), px(120.)), grid, None),
            Step::Fits
        );
    }

    #[test]
    fn a_grid_held_past_both_edges_snaps_ends() {
        let mut opening = Opening::new((20, 5));
        let grid = size(px(210.), px(110.));
        for width in [880., 875.] {
            let asks = steps(&mut opening, size(px(width), px(120.)), grid, None);
            assert!(matches!(asks, Step::Ask(_)), "{asks:?}");
        }
        assert_eq!(
            steps(&mut opening, size(px(870.), px(120.)), grid, None),
            Step::Held("the layout")
        );
    }

    #[test]
    fn a_tall_ask_stops_at_the_largest_window() {
        let mut opening = Opening::new((20, 200));
        let cell = size(px(10.), px(144.));
        let (viewport, grid) = (size(px(900.), px(800.)), size(px(205.), px(720.)));
        let to = step(&mut opening, viewport, grid, cell, None, 2.);
        assert_eq!(to, Step::Ask(size(px(900.), px(8192.))));
        let grid = size(px(205.), px(8112.));
        let viewport = size(px(900.), px(8192.));
        assert_eq!(
            step(&mut opening, viewport, grid, cell, None, 2.),
            Step::Held("the largest window")
        );
    }

    #[test]
    fn a_negative_room_keeps_the_least_window() {
        let mut opening = Opening::new((20, 5));
        let room = Some(size(px(-60.), px(-60.)));
        let viewport = size(px(900.), px(300.));
        let to = match steps(&mut opening, viewport, size(px(400.), px(200.)), room) {
            Step::Ask(to) => to,
            other => panic!("{other:?}"),
        };
        assert_eq!(to, size(px(100.), px(100.)));
    }

    #[test]
    fn the_screen_ends_it() {
        let mut opening = Opening::new((500, 200));
        let room = Some(size(px(1400.), px(830.)));
        let viewport = size(px(1400.), px(830.));
        assert_eq!(
            steps(&mut opening, viewport, size(px(1120.), px(800.)), room),
            Step::Held("the screen")
        );
    }
}
