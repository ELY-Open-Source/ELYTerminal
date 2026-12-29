use std::{
    collections::BTreeSet,
    sync::mpsc,
    time::{Duration, Instant},
};

use x11rb::{
    COPY_DEPTH_FROM_PARENT,
    protocol::xproto::{ConfigureWindowAux, CreateWindowAux, PropMode, WindowClass},
    wrapper::ConnectionExt as _,
};

use super::*;
use crate::testx11::Xvfb;

/// The pixels of `boxes`, each once: none overlaps another.
fn pixels(boxes: &[Rect]) -> BTreeSet<(i32, i32)> {
    let mut all = BTreeSet::new();
    for &[x, y, width, height] in boxes {
        for (px, py) in (x..x + width).flat_map(|px| (y..y + height).map(move |py| (px, py))) {
            assert!(all.insert((px, py)), "({px}, {py}) twice in {boxes:?}");
        }
    }
    all
}

/// Her pixels no cover holds.
fn left(her: Rect, covers: &[Rect]) -> BTreeSet<(i32, i32)> {
    let covered = |&(x, y): &(i32, i32)| {
        (covers.iter())
            .any(|&[cx, cy, w, h]| (cx..cx + w).contains(&x) && (cy..cy + h).contains(&y))
    };
    pixels(&[her]).into_iter().filter(|p| !covered(p)).collect()
}

#[test]
fn what_shows_of_her_is_her_box_less_each_cover() {
    let her = [10, 20, 30, 24];
    let places = [-40, -5, 0, 7, 15, 29, 39, 60];
    for x in places {
        for y in places {
            for size in [[5, 5], [12, 40], [60, 8], [80, 90]] {
                let covers = [[x, y, size[0], size[1]], [y, x, size[1], size[0]]];
                let shown = uncovered(her, &covers);
                assert!(
                    shown.iter().all(|&[_, _, w, h]| w > 0 && h > 0),
                    "{shown:?}"
                );
                assert_eq!(pixels(&shown), left(her, &covers), "{covers:?}");
            }
        }
    }
    assert_eq!(uncovered(her, &[]), vec![her]);
}

/// An X server with a frame round the main window, her override-redirect window over it and another window, all mapped.
struct Desk {
    xvfb: Xvfb,
    connection: RustConnection,
    root: u32,
    frame: u32,
    main: u32,
    pet: u32,
    other: u32,
}

impl Desk {
    fn new() -> Self {
        let xvfb = Xvfb::start();
        let (connection, screen) = x11rb::connect(Some(&xvfb.display)).expect("the test connects");
        let root = connection.setup().roots[screen].root;
        let mut desk = Self {
            xvfb,
            connection,
            root,
            frame: 0,
            main: 0,
            pet: 0,
            other: 0,
        };
        desk.frame = desk.window(root, [100, 300, 800, 620], false);
        desk.main = desk.window(desk.frame, [0, 20, 800, 600], false);
        desk.pet = desk.window(root, [200, 196, 112, 124], true);
        desk.other = desk.window(root, [0, 0, 250, 250], false);
        desk
    }

    fn window(&self, parent: u32, place: Rect, redirect: bool) -> u32 {
        let id = self.connection.generate_id().expect("a window id");
        self.window_as(id, parent, place, redirect);
        id
    }

    fn window_as(&self, id: u32, parent: u32, [x, y, width, height]: Rect, redirect: bool) {
        let aux = CreateWindowAux::new().override_redirect(u32::from(redirect));
        let (x, y, width, height) = (x as i16, y as i16, width as u16, height as u16);
        let class = WindowClass::INPUT_OUTPUT;
        (self.connection)
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                id,
                parent,
                x,
                y,
                width,
                height,
                0,
                class,
                0,
                &aux,
            )
            .expect("the request")
            .check()
            .expect("a window");
        (self.connection.map_window(id).expect("the request").check()).expect("mapped");
    }

    fn covers(&self) -> Covers {
        Covers::new(Some(&self.xvfb.display), self.pet, self.main).expect("the covers read")
    }

    fn stack(&self, covers: &Covers, windows: &[u32]) {
        let (root, atom) = (self.root, covers.stacking);
        (self.connection.change_property32(
            PropMode::REPLACE,
            root,
            atom,
            AtomEnum::WINDOW,
            windows,
        ))
        .expect("the request")
        .check()
        .expect("a stack");
    }

    fn extents(&self, window: u32, atom: Atom, widths: &[u32]) {
        (self.connection.change_property32(
            PropMode::REPLACE,
            window,
            atom,
            AtomEnum::CARDINAL,
            widths,
        ))
        .expect("the request")
        .check()
        .expect("extents");
    }

    fn put(&self, window: u32, x: i32, y: i32) {
        (self
            .connection
            .configure_window(window, &ConfigureWindowAux::new().x(x).y(y)))
        .expect("the request")
        .check()
        .expect("moved");
    }

    /// Her shape as the X server holds it, in her pixels, never a list of no boxes: Mutter takes that as no shape and paints her whole box.
    fn shape(&self) -> BTreeSet<(i32, i32)> {
        let reply = (self.connection.shape_get_rectangles(self.pet, SK::BOUNDING))
            .expect("the request")
            .reply()
            .expect("her shape");
        assert!(!reply.rectangles.is_empty(), "her shape lists no boxes");
        let boxes: Vec<Rect> = (reply.rectangles.iter())
            .map(|r| [r.x.into(), r.y.into(), r.width.into(), r.height.into()])
            .collect();
        let inside = |&(x, y): &(i32, i32)| (0..112).contains(&x) && (0..124).contains(&y);
        pixels(&boxes).into_iter().filter(inside).collect()
    }
}

/// Her pixels, in her window, that `cover`, at root place, leaves.
fn showing(cover: Option<Rect>) -> BTreeSet<(i32, i32)> {
    let her = [200, 196, 112, 124];
    let left = left(her, cover.as_slice());
    left.into_iter().map(|(x, y)| (x - 200, y - 196)).collect()
}

fn read(covers: &Covers) -> Option<BTreeSet<(i32, i32)>> {
    let shown = covers.shown().expect("read");
    shown.map(|boxes| pixels(&boxes))
}

#[test]
fn a_window_over_the_main_one_covers_her_and_one_under_it_does_not() {
    let desk = Desk::new();
    let covers = desk.covers();
    assert_eq!(read(&covers), None, "no stack named, nothing cut");
    desk.stack(&covers, &[desk.main, desk.other]);
    assert_eq!(
        read(&covers),
        Some(showing(Some([0, 0, 250, 250]))),
        "over the main one"
    );
    desk.stack(&covers, &[desk.other, desk.main]);
    assert_eq!(read(&covers), Some(showing(None)), "under the main one");
    desk.stack(&covers, &[desk.main, desk.other]);
    desk.put(desk.other, 600, 0);
    assert_eq!(read(&covers), Some(showing(None)), "moved off her");
    // Its own frame's shadow, 70 pixels wide, reaches over her; the window itself does not.
    desk.put(desk.other, 0, 0);
    desk.extents(desk.other, covers.client, &[0, 0, 0, 0]);
    let shadowed = desk.window(desk.root, [312, 0, 300, 300], false);
    desk.extents(shadowed, covers.client, &[70, 0, 0, 0]);
    desk.stack(&covers, &[desk.main, shadowed]);
    assert_eq!(
        read(&covers),
        Some(showing(None)),
        "a shadow does not cover her"
    );
    // A window manager's frame, 30 pixels to the left, does.
    desk.extents(shadowed, covers.client, &[0, 0, 0, 0]);
    desk.extents(shadowed, covers.server, &[30, 0, 0, 0]);
    assert_eq!(
        read(&covers),
        Some(showing(Some([282, 0, 330, 300]))),
        "its frame covers her"
    );
    // Extents a window cannot have leave it out, logged.
    let odd = desk.window(desk.root, [220, 150, 40, 300], false);
    desk.stack(&covers, &[desk.main, odd]);
    assert_eq!(
        read(&covers),
        Some(showing(Some([220, 150, 40, 300]))),
        "a thin window"
    );
    desk.extents(odd, covers.client, &[30, 30, 0, 0]);
    assert_eq!(
        read(&covers),
        Some(showing(None)),
        "narrower than its shadow"
    );
    desk.extents(odd, covers.client, &[0, 0, 0, 0]);
    desk.extents(odd, covers.server, &[u32::MAX, 0, 0, 0]);
    assert_eq!(
        read(&covers),
        Some(showing(None)),
        "a frame wider than any screen"
    );
    desk.extents(odd, covers.server, &[0, 0, 0, i32::MAX as u32]);
    assert_eq!(
        read(&covers),
        Some(showing(None)),
        "a frame that runs past the end"
    );
    desk.extents(odd, covers.server, &[0; 5]);
    assert_eq!(
        read(&covers),
        Some(showing(None)),
        "a frame of more than four widths"
    );
}

#[test]
fn the_watch_cuts_her_at_each_change_and_ends_when_her_window_goes() {
    let desk = Desk::new();
    let covers = desk.covers();
    let within = || Instant::now() + Duration::from_secs(20);
    // Her shape's changes come on a connection of their own, so a missed one fails in time.
    let (listener, _) = x11rb::connect(Some(&desk.xvfb.display)).expect("the listener connects");
    (listener.shape_select_input(desk.pet, true))
        .expect("the request")
        .check()
        .expect("her shape is watched");
    let (told, heard) = mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(event) = listener.wait_for_event() {
            if matches!(event, Event::ShapeNotify(_)) && told.send(()).is_err() {
                return;
            }
        }
    });
    let watching = watch(Some(&desk.xvfb.display), desk.pet, desk.main).expect("the watch starts");
    let reshaped = |what: &str| {
        let left = within().saturating_duration_since(Instant::now());
        let heard = heard.recv_timeout(left);
        heard.unwrap_or_else(|_| panic!("her shape does not change within 20 seconds: {what}"));
        desk.shape()
    };
    desk.stack(&covers, &[desk.main, desk.other]);
    assert_eq!(reshaped("cut"), showing(Some([0, 0, 250, 250])), "cut");
    // Only the covering window's own frame changes: its shadow takes it off her, then gives it back.
    desk.extents(desk.other, covers.client, &[0, 50, 0, 0]);
    assert_eq!(
        reshaped("its shadow grew"),
        showing(None),
        "its shadow grew"
    );
    desk.extents(desk.other, covers.client, &[0, 0, 0, 0]);
    assert_eq!(
        reshaped("its shadow went"),
        showing(Some([0, 0, 250, 250])),
        "its shadow went"
    );
    desk.put(desk.other, 150, 150);
    assert_eq!(
        reshaped("all covered"),
        showing(Some([150, 150, 250, 250])),
        "all covered"
    );
    // The window manager stops naming its stack: nothing cuts her, until it names it again.
    (desk
        .connection
        .delete_property(desk.root, covers.stacking)
        .expect("the request")
        .check())
    .expect("no stack");
    assert_eq!(
        reshaped("whole without a stack"),
        showing(None),
        "whole without a stack"
    );
    desk.stack(&covers, &[desk.main, desk.other]);
    assert_eq!(
        reshaped("all covered again"),
        showing(Some([150, 150, 250, 250])),
        "all covered again"
    );
    // A window gone, though the stack still names it, covers nothing.
    (desk
        .connection
        .destroy_window(desk.other)
        .expect("the request")
        .check())
    .expect("gone");
    assert_eq!(reshaped("whole again"), showing(None), "whole again");
    // A new window takes the gone one's id while the stack names it throughout: its own frame's change is seen too.
    desk.window_as(desk.other, desk.root, [0, 0, 250, 250], false);
    assert_eq!(
        reshaped("cut by the id's new window"),
        showing(Some([0, 0, 250, 250])),
        "cut by the id's new window"
    );
    desk.extents(desk.other, covers.client, &[0, 50, 0, 0]);
    assert_eq!(
        reshaped("the new window's shadow grew"),
        showing(None),
        "the new window's shadow grew"
    );
    // The window manager puts a new frame round the main window.
    let frame = desk.window(desk.root, [100, 300, 800, 620], false);
    (desk
        .connection
        .reparent_window(desk.main, frame, 0, 20)
        .expect("the request")
        .check())
    .expect("reframed");
    (desk
        .connection
        .destroy_window(desk.frame)
        .expect("the request")
        .check())
    .expect("gone");
    let other = desk.window(desk.root, [0, 0, 250, 250], false);
    desk.stack(&covers, &[desk.main, other]);
    assert_eq!(
        reshaped("cut after the new frame"),
        showing(Some([0, 0, 250, 250])),
        "cut after the new frame"
    );
    (desk
        .connection
        .destroy_window(desk.pet)
        .expect("the request")
        .check())
    .expect("she goes");
    let (ended, end) = mpsc::channel();
    std::thread::spawn(move || ended.send(watching.join().is_ok()));
    let left = within().saturating_duration_since(Instant::now());
    assert_eq!(
        end.recv_timeout(left),
        Ok(true),
        "the watch ends within 20 seconds"
    );
}
