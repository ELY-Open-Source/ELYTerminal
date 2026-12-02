use std::time::Duration;

use gpui::{Bounds, WindowId, point, size};

use super::{
    look::Mark,
    stand::{moved, span, step, within},
    *,
};
use crate::sessions::orb::Look;

/// Her, `mood` since `since`, come long before.
fn ely(mood: Mood, since: Instant) -> Pet {
    Pet {
        rig: Rc::new(Rig::new()),
        mood,
        since,
        shown: since - Duration::from_secs(60),
        petted: None,
        act: Act::Calm,
        last: None,
        eased: None,
        edge: Edge::Top,
        rise: HEAD + ROOM,
        anchor: None,
        at: 140.0,
        placed: 140.0,
        drag: None,
        body: None,
        hovered: false,
        low: false,
        main: WindowHandle::new(WindowId::from(1)),
        glue: None,
        _watch: Vec::new(),
    }
}

#[test]
fn she_follows_the_session_shown_and_leaves_the_others_alone() {
    let looks = |shown| {
        shown_mood(
            [Some(Look::Idle), Some(Look::Error), Some(Look::Waiting)].into_iter(),
            shown,
        )
    };
    assert_eq!(looks(0), Mood::Calm, "the session shown is calm");
    assert_eq!(looks(1), Mood::Error, "the one shown frets her");
    assert_eq!(looks(2), Mood::Waiting, "the one shown makes her wait");
    assert_eq!(
        shown_mood([None].into_iter(), 0),
        Mood::Calm,
        "a session with no mark"
    );
}

#[test]
fn peeking_low_sinks_her_by_low_and_a_hover_eases_her_back() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let whole = ely(Mood::Calm, start).pose(at(1000)).lift;
    let mut pet = ely(Mood::Calm, start);
    pet.low = true;
    let low = pet.pose(at(1000)).lift;
    assert!((whole - low - LOW).abs() < 0.01, "{whole} then {low}");
    pet.low = false;
    pet.ease(at(1000));
    let rising = pet.pose(at(1100)).lift;
    assert!(
        low < rising && rising < whole,
        "eased: {low}, {rising}, {whole}"
    );
    assert!(
        (pet.pose(at(1400)).lift - whole).abs() < 1.0,
        "back by EASE"
    );
}

#[test]
fn a_change_of_mood_or_a_press_eases_her_from_where_she_is_though_the_act_stays() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    // A wait hops her, a press winks, and a program starts working inside the wink.
    let mut pet = ely(Mood::Waiting, start);
    pet.press(at(2250));
    let before = pet.pose(at(2750));
    pet.feel(Mood::Working, at(2750));
    let after = pet.pose(at(2751));
    assert_eq!((before.act, after.act), (Act::Wink, Act::Wink));
    assert!(
        (after.lift - before.lift).abs() < 1.0,
        "no drop: {} then {}",
        before.lift,
        after.lift
    );
    let marks: Vec<Mark> = after.marks.iter().map(|(mark, _)| *mark).collect();
    assert!(
        marks.contains(&Mark::Bang),
        "the wait's mark fades: {marks:?}"
    );
    // An old finish clears mid-glance: calm before and after, her eyes turn back at her pace.
    let mut pet = ely(Mood::Done, start);
    let before = pet.pose(at(13_600));
    pet.feel(Mood::Calm, at(13_600));
    let after = pet.pose(at(13_601));
    assert_eq!((before.act, after.act), (Act::Calm, Act::Calm));
    assert!(
        before.look.0 < -5.0 && (after.look.0 - before.look.0).abs() < 0.5,
        "no snap: {:?} then {:?}",
        before.look,
        after.look
    );
    let later = pet.pose(at(14_000));
    assert!(
        pet.eased.is_none() && later.look.0.abs() < 0.5,
        "eased in by then"
    );
    // A second press mid-hop restarts the wink without a drop.
    let mut pet = ely(Mood::Calm, start);
    pet.press(at(1000));
    let before = pet.pose(at(1300));
    pet.press(at(1300));
    let after = pet.pose(at(1301));
    assert!(
        before.lift > 10.0 && (after.lift - before.lift).abs() < 1.0,
        "no drop: {} then {}",
        before.lift,
        after.lift
    );
}

#[test]
fn a_press_on_her_while_she_dozes_wakes_her() {
    let start = Instant::now();
    let at = |secs: u64| start + Duration::from_secs(secs);
    let mut pet = ely(Mood::Calm, start);
    assert_eq!(pet.pose(at(400)).act, Act::Doze);
    pet.press(at(400));
    assert_eq!(pet.pose(at(402)).act, Act::Calm, "awake");
    assert_eq!(
        pet.pose(at(701)).act,
        Act::Doze,
        "five calm minutes on, asleep again"
    );
}

#[test]
fn she_stands_on_the_top_edge_while_her_box_fits_above_it() {
    assert_eq!(edge(HEAD + ROOM), Edge::Top, "just room for her");
    assert_eq!(edge(400.0), Edge::Top);
    assert_eq!(edge(HEAD + ROOM - 0.5), Edge::Bottom, "half a point short");
    assert_eq!(edge(0.0), Edge::Bottom, "a window at the work area's top");
    assert_eq!(edge(-30.0), Edge::Bottom, "a window above it");
}

#[test]
fn she_holds_the_edge_of_any_pane_where_a_drag_left_her() {
    assert_eq!(within((0.0, 1200.0), 140.0), 140.0);
    assert_eq!(within((0.0, 1200.0), 900.0), 900.0, "dragged right");
    assert_eq!(within((0.0, 1200.0), 0.0), 0.0, "dragged to its left end");
    assert_eq!(
        within((0.0, 600.0), 900.0),
        600.0 - WIDTH,
        "a narrower pane"
    );
    assert_eq!(within((0.0, 200.0), 140.0), 200.0 - WIDTH);
    assert_eq!(
        within((0.0, 100.0), 140.0),
        0.0,
        "narrower than she is, she stands at its left"
    );
}

#[test]
fn on_the_bottom_edge_she_stands_clear_of_the_side_columns() {
    let pane = Bounds::new(point(px(0.), px(0.)), size(px(1200.), px(700.)));
    let body = Bounds::new(point(px(220.), px(38.)), size(px(700.), px(662.)));
    let bottom = span(pane, Edge::Bottom, Some(body));
    assert_eq!(bottom, (220.0, 920.0));
    assert_eq!(within(bottom, 140.0), 220.0, "not over the sessions' foot");
    assert_eq!(within(bottom, 900.0), 920.0 - WIDTH, "nor the right column");
    assert_eq!(
        span(pane, Edge::Top, Some(body)),
        (0.0, 1200.0),
        "above the window"
    );
    assert_eq!(
        span(pane, Edge::Bottom, None),
        (0.0, 1200.0),
        "no column laid yet"
    );
}

#[test]
fn on_wayland_she_shows_on_a_whole_pixel_step_inside_her_span() {
    let odd = 121.0 / 120.0;
    // No step of 120 points fits 241 to 329: she stays unsnapped, inside.
    assert_eq!(step((241.0, 441.0), 241.0, odd), 241.0);
    // gpui truncates an anchor, so a fallback lands on a whole point inside.
    assert_eq!(step((241.5, 442.0), 241.5, odd), 242.0);
    // Shown at 360, a drag of 120 lands on 480.
    assert_eq!(
        step((241.0, 841.0), within((241.0, 841.0), 241.0), odd),
        360.0
    );
    assert_eq!(step((241.0, 841.0), 360.0 + 120.0, odd), 480.0);
    for scale in [1.0, 1.1, 1.25, 1.5, odd, 2.0] {
        for from in [0.0, 97.0, 241.0, 241.5] {
            for wide in [112.0, 150.0, 400.0] {
                let span = (from, from + wide);
                for at in [-50.0, from, from + 13.3, from + 77.0, 2000.0] {
                    let x = step(span, within(span, at), scale);
                    // A span her width exactly, from half a point, holds no whole point: she keeps clear of its left.
                    let room = from.ceil() + WIDTH <= from + wide;
                    assert!(
                        x >= from && (x + WIDTH <= from + wide || !room),
                        "{x} at {scale}"
                    );
                    assert_eq!(x, x.trunc(), "{x} at {scale}");
                    assert_eq!(step(span, x, scale), x, "{x} at {scale}");
                }
            }
        }
    }
}

#[test]
fn a_drag_counts_each_move_at_the_scale_it_reads() {
    // From 140 at 100%, 60 pixels right, then 150% with the pointer still.
    let drag = moved((1000.0, 140.0), (1060.0, 1.0));
    assert_eq!(drag, (1060.0, 200.0));
    let drag = moved(drag, (1060.0, 1.5));
    assert_eq!(
        drag,
        (1060.0, 200.0),
        "a scale change alone moves her nowhere"
    );
    assert_eq!(moved(drag, (1090.0, 1.5)), (1090.0, 220.0));
}
