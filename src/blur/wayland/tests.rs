use std::{
    os::unix::net::UnixStream,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use wayland_protocols::ext::background_effect::v1::server::ext_background_effect_manager_v1 as manager;
use wayland_server::{
    Client, DataInit, Dispatch as Serve, Display, DisplayHandle, GlobalDispatch, New,
    backend::ClientData,
};

use super::*;

struct Compositor;

struct Peer;

impl ClientData for Peer {}

impl GlobalDispatch<manager::ExtBackgroundEffectManagerV1, ()> for Compositor {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<manager::ExtBackgroundEffectManagerV1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl Serve<manager::ExtBackgroundEffectManagerV1, ()> for Compositor {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &manager::ExtBackgroundEffectManagerV1,
        _: manager::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

/// Reads a compositor that offers `ext_background_effect_v1` when `blurs`, and no primary selection.
fn read_from(blurs: bool) {
    crate::testlog::init();
    let (window_end, compositor_end) = UnixStream::pair().expect("a socket pair");
    let stop = Arc::new(AtomicBool::new(false));
    let serving = stop.clone();
    let server = thread::spawn(move || {
        let mut display = Display::<Compositor>::new().expect("a display");
        let mut handle = display.handle();
        if blurs {
            handle.create_global::<Compositor, manager::ExtBackgroundEffectManagerV1, ()>(1, ());
        }
        handle
            .insert_client(compositor_end, Arc::new(Peer))
            .expect("the window connects");
        while !serving.load(Ordering::Acquire) {
            display.dispatch_clients(&mut Compositor).expect("requests");
            display.flush_clients().expect("events");
            thread::sleep(Duration::from_millis(1));
        }
    });
    let connection = Connection::from_socket(window_end).expect("libwayland connects");
    let display = NonNull::new(connection.backend().display_ptr().cast()).expect("a display");
    // SAFETY: the test's live display, which outlives the read.
    unsafe { offers(display) }.expect("the globals read");
    stop.store(true, Ordering::Release);
    server.join().expect("the compositor ends");
}

#[test]
fn gpui_s_way_to_blur_and_the_primary_selection_are_named() {
    read_from(true);
    assert!(!PRIMARY.load(Ordering::Relaxed));
    assert!(crate::testlog::logged(
        "clipboard: the compositor offers a primary selection: false"
    ));
    assert!(crate::testlog::logged(
        "blur: gpui blurs the window's pane through ext_background_effect_v1"
    ));
}

#[test]
fn without_either_protocol_the_desktop_shows_clear() {
    read_from(false);
    assert!(crate::testlog::logged(
        "blur: the compositor offers neither ext_background_effect_v1 nor org_kde_kwin_blur; a see-through window shows the desktop clear"
    ));
}
