use std::{
    ffi::c_void,
    mem,
    ptr::NonNull,
    sync::atomic::{AtomicBool, Ordering},
};

use anyhow::Context as _;
use gpui::Window;
use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use wayland_backend::client::Backend;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry::WlRegistry,
};

/// Whether the compositor offers a primary selection; X11 always does.
pub(super) static PRIMARY: AtomicBool = AtomicBool::new(true);

/// The globals' listing, which nothing else asks of.
struct Globals;

/// Reads what `window`'s compositor offers: a primary selection, and which way gpui blurs; nothing off Wayland.
pub fn read(window: &Window) {
    let Ok(display) = window.display_handle() else {
        log::error!("blur: gpui gave no display handle");
        return;
    };
    let RawDisplayHandle::Wayland(display) = display.as_raw() else {
        return;
    };
    // SAFETY: gpui's live display.
    if let Err(error) = unsafe { offers(display.display) } {
        log::error!("{error:#}");
    }
}

/// Logs and keeps what the compositor on `display` offers; `display` must be live.
unsafe fn offers(display: NonNull<c_void>) -> anyhow::Result<()> {
    // SAFETY: the caller's live display.
    let backend = unsafe { Backend::from_foreign_display(display.as_ptr().cast()) };
    let connection = Connection::from_backend(backend);
    let (globals, _) =
        registry_queue_init::<Globals>(&connection).context("blur: Wayland's globals")?;
    let offered = |name: &str| {
        globals
            .contents()
            .with_list(|list| list.iter().any(|global| global.interface == name))
    };
    let primary = offered("zwp_primary_selection_device_manager_v1");
    PRIMARY.store(primary, Ordering::Relaxed);
    log::info!("clipboard: the compositor offers a primary selection: {primary}");
    if offered("ext_background_effect_manager_v1") {
        log::info!("blur: gpui blurs the window's pane through ext_background_effect_v1");
    } else if offered("org_kde_kwin_blur_manager") {
        log::info!("blur: gpui blurs the window through org_kde_kwin_blur");
    } else {
        log::info!(
            "blur: the compositor offers neither ext_background_effect_v1 nor org_kde_kwin_blur; a see-through window shows the desktop clear"
        );
    }
    // A drop destroys the registry through the display, which gpui may close first.
    mem::forget((globals, connection));
    Ok(())
}

impl Dispatch<WlRegistry, GlobalListContents> for Globals {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(test)]
mod tests;
