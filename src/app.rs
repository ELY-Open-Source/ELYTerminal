use std::{borrow::Cow, cell::RefCell, path::Path, rc::Rc, sync::Arc, time::Duration};

use anyhow::Context as _;
use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    App, AppContext, Bounds, Context, DisplayId, ImageAssetLoader, Pixels, Resource, Size, Task,
    TitlebarOptions, Window, WindowBounds, WindowDecorations, WindowHandle, WindowOptions, point,
    px, size,
};

#[cfg(target_os = "macos")]
use crate::term::mac;
use crate::{
    blur, i18n, keymap, menus,
    sessions::Program,
    settings::{self, Place, SettingsStore},
    term::{ICONS, Launch, MONO, config, shell::ShellIntegration, spawn},
    themes, updates,
    workspace::{TITLE, Workspace},
};

pub mod args;
mod cells;
mod refused;
mod started;

pub use cells::in_cells;
pub use refused::refused;
pub use started::{Ready, after_start};

/// How long the window's size holds before it is kept, so a drag saves once.
const SETTLE: Duration = Duration::from_millis(500);

/// The id the macOS bundle and Linux desktop entry share.
pub const APP_ID: &str = "com.zacharyzhang.elyterminal";

/// Fonts, settings, language and scripts, checked before any window; the start is done once its `Ready` is sent.
pub fn start(cx: &mut App) -> anyhow::Result<Ready> {
    let ready = started::gate(cx);
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf")),
            Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Italic.ttf")),
            Cow::Borrowed(include_bytes!(
                "../assets/fonts/JetBrainsMono-BoldItalic.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../assets/fonts/JetBrainsMonoNerdFontMono-Regular.ttf"
            )),
        ])
        .context("app: the bundled fonts failed to register")?;
    let names = cx.text_system().all_font_names();
    for family in [MONO, ICONS] {
        anyhow::ensure!(
            names.iter().any(|name| name == family),
            "app: {family} is not among the registered fonts"
        );
    }
    SettingsStore::init(cx)?;
    i18n::init(cx);
    crate::interface::init(cx);
    #[cfg(windows)]
    updates::windows::sweep();
    // An AppImage's mount goes with it, and an update renames over a binary, so a restart's path is taken now.
    #[cfg(target_os = "linux")]
    cx.set_restart_path(updates::linux::restart_path()?);
    updates::start(cx);
    ShellIntegration::init(cx)?;
    settings::window::init(cx);
    menus::init(cx);
    keymap::init(cx);
    crate::control::start(cx);
    cx.set_app_identity(APP_ID, TITLE);
    // A press on a notification goes to the window whose session posted it, or to a newer release's page.
    cx.on_system_notification_response(|response, cx| {
        let tag = response.tag;
        if updates::pressed(&tag, cx) {
            return;
        }
        let pressed = cx
            .windows()
            .into_iter()
            .filter_map(|window| window.downcast::<Workspace>())
            .any(|workspace| {
                workspace
                    .update(cx, |this, window, cx| this.pressed(&tag, window, cx))
                    .unwrap_or(false)
            });
        if !pressed {
            log::info!("app: notification {tag} pressed, but no session holds it");
        }
    });
    // Settings alone hold no terminal, so they go with the last one.
    cx.on_window_closed(|cx, _| {
        let windows = cx.windows();
        if !windows
            .iter()
            .any(|window| window.downcast::<Workspace>().is_some())
        {
            log::info!("app: no terminal window left; quitting");
            cx.quit();
        }
    })
    .detach();
    #[cfg(target_os = "macos")]
    {
        mac::repeat_held_keys();
        mac::deliver_command_key_ups()?;
    }
    #[cfg(target_os = "linux")]
    themes::omarchy::start(cx)?;
    themes::apply(cx);
    let chosen = |settings: &settings::Settings| {
        let theme = (settings.theme.clone(), settings.dark_theme.clone());
        (
            theme,
            settings.custom_themes.clone(),
            settings.background_opacity,
            !settings.background_image.is_empty(),
        )
    };
    let mut image = SettingsStore::get(cx).background_image.clone();
    cx.observe_global::<SettingsStore>(move |cx| {
        let now = SettingsStore::get(cx).background_image.clone();
        // A picture named anew reads its file, not gpui's cache.
        if now != image && !now.is_empty() {
            let path: Arc<Path> = Path::new(&now).into();
            cx.remove_asset::<ImageAssetLoader>(&Resource::Path(path));
            log::info!("app: the background image reads {now} afresh");
        }
        image = now;
    })
    .detach();
    let mut worn = chosen(SettingsStore::get(cx));
    cx.observe_global::<SettingsStore>(move |cx| {
        let now = chosen(SettingsStore::get(cx));
        if now != worn {
            worn = now;
            themes::apply(cx);
        }
    })
    .detach();
    Ok(ready)
}

/// Opens the main window running `launch`, started for `program`.
pub fn open(
    launch: Launch,
    program: Program,
    cx: &mut App,
) -> anyhow::Result<Task<anyhow::Result<WindowHandle<Workspace>>>> {
    let (pty, events) = spawn(&launch, (80, 24), (8, 16), config(SettingsStore::get(cx)))?;
    open_started((pty, events, launch), program, cx)
}

/// A session Windows handed over: a new row in the main window, else the first one.
#[cfg(windows)]
pub async fn adopt(
    handoff: crate::defterm::Handoff,
    cx: &mut gpui::AsyncApp,
) -> anyhow::Result<()> {
    let title = handoff.title.clone();
    let (started, main) = cx.update(|cx| {
        let started = crate::term::adopt(handoff, config(SettingsStore::get(cx)))?;
        let main = cx
            .windows()
            .into_iter()
            .find_map(|window| window.downcast::<Workspace>());
        anyhow::Ok((started, main))
    })?;
    log::info!("app: a handed session, titled {title:?}, opens");
    let main = match main {
        Some(main) => {
            main.update(cx, |workspace, window, cx| {
                workspace.adopt(started, window, cx)
            })?;
            main
        }
        None => {
            let main = cx
                .update(|cx| open_started(started, Program::default(), cx))?
                .await?;
            cx.update(|cx| in_cells(main, cx))?;
            main
        }
    };
    main.update(cx, |_, window, _| window.activate_window())?;
    cx.update(|cx| cx.activate(true));
    // A copy COM started may lack Windows' leave to take the front.
    cx.spawn(async move |cx| {
        cx.background_executor().timer(SETTLE).await;
        let front = main.update(cx, |_, window, _| {
            let front = window.is_window_active();
            if !front {
                window.request_attention();
            }
            front
        });
        match front {
            Ok(true) => log::info!("app: a handed session's window is in front"),
            Ok(false) => {
                log::warn!("app: Windows kept a handed session's window behind; it flashes")
            }
            Err(error) => log::error!("app: a handed session's window went: {error:#}"),
        }
    })
    .detach();
    Ok(())
}

/// The folder a `file://` URL the system hands over names, as macOS does a folder dropped on the icon.
pub fn dropped_folder(url: &str) -> anyhow::Result<std::path::PathBuf> {
    crate::term::file_uri(url.as_bytes())
        .filter(|path| path.is_dir())
        .with_context(|| format!("app: {url} names no folder to open"))
}

/// A folder dropped on the app's icon while it runs: a session there in the main window.
pub fn dropped(url: &str, cx: &mut App) -> anyhow::Result<()> {
    let folder = dropped_folder(url)?;
    log::info!("app: {} dropped on the icon", folder.display());
    let main = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<Workspace>())
        .context("app: no main window for a dropped folder")?;
    main.update(cx, |workspace, window, cx| {
        window.activate_window();
        workspace.here(folder, window, cx)
    })??;
    cx.activate(true);
    Ok(())
}

/// Opens the main window on a started session.
fn open_started(
    (pty, events, launch): (crate::term::Pty, crate::term::Events, Launch),
    program: Program,
    cx: &mut App,
) -> anyhow::Result<Task<anyhow::Result<WindowHandle<Workspace>>>> {
    let (bounds, display_id) = opening_bounds(cx);
    let maximized = SettingsStore::get(cx).window_maximized;
    if maximized {
        log::info!("app: the window was left maximized; it opens so, {bounds:?} restoring it");
    }
    let background = blur::appearance(SettingsStore::get(cx));
    let least = px(*settings::WINDOW.start());
    let options = WindowOptions {
        window_bounds: Some(opening(bounds, maximized)),
        display_id,
        // No smaller than the settings keep.
        window_min_size: Some(size(least, least)),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            appears_transparent: true,
            traffic_light_position: Some(cx.theme().traffic_light_origin()),
        }),
        // Ely's columns draw the controls; only Linux reads this, and must not draw its own.
        window_decorations: Some(WindowDecorations::Client),
        window_background: background,
        ..Default::default()
    };
    // Windows' wheel settings, read where gpui reads its own.
    #[cfg(windows)]
    crate::term::keep_wheel()?;
    let opening = cx.open_window(options, |window, cx| {
        window.set_app_id(APP_ID);
        window
            .observe_window_appearance(|_, cx| themes::apply(cx))
            .detach();
        cx.new(|cx| {
            keep_bounds(window, cx);
            Workspace::new((pty, events, launch), program, window, cx)
        })
    });
    Ok(cx.spawn(async move |cx| {
        let window = opening
            .await
            .context("app: the main window does not open")?;
        cx.update(|cx| crate::pet::follow(window, cx));
        log::info!(
            "app: main window open at {:?}, blur: {background:?} on {}",
            bounds,
            std::env::consts::OS
        );
        Ok(window)
    }))
}

/// Maximized over the kept bounds when it was left maximized.
fn opening(bounds: Bounds<Pixels>, maximized: bool) -> WindowBounds {
    if maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

/// The kept size and place on its display, else centered on the primary.
fn opening_bounds(cx: &App) -> (Bounds<Pixels>, Option<DisplayId>) {
    let settings = SettingsStore::get(cx);
    let kept = size(px(settings.window_width), px(settings.window_height));
    if let Some(place) = &settings.window_place {
        let displays = cx.displays();
        let ids: Vec<_> = displays
            .iter()
            .map(|display| display.uuid().ok().map(|id| id.to_string()))
            .collect();
        if let Some(at) = named(&ids, &place.display) {
            let display = &displays[at];
            let area = display.visible_bounds();
            let origin = display.bounds().origin + point(px(place.x), px(place.y));
            match placed(Bounds::new(origin, kept), display.bounds(), area) {
                Some(bounds) => {
                    log::info!("app: the window opens where it was left, on {area:?}");
                    return (bounds, Some(display.id()));
                }
                None => log::info!("app: the kept place lies off its display; centered"),
            }
        }
    }
    let room = cx
        .primary_display()
        .map(|display| display.visible_bounds().size);
    let fitted = fit(kept, room);
    // macOS grows a window by a point on a side whose edge falls on a half point.
    let centered = Bounds::centered(None, fitted, cx);
    (
        Bounds::new(centered.origin.map(|at| at.round()), fitted),
        None,
    )
}

/// The one display of `ids` named `kept`; none when gone or shared.
fn named(ids: &[Option<String>], kept: &str) -> Option<usize> {
    let mut found = (0..ids.len()).filter(|&at| ids[at].as_deref() == Some(kept));
    match (found.next(), found.next()) {
        (Some(at), None) => Some(at),
        (None, _) => {
            log::info!("app: display {kept} is gone; centered");
            None
        }
        (Some(_), Some(_)) => {
            log::info!("app: display {kept} names more than one display; centered");
            None
        }
    }
}

/// `kept` fitted and moved inside `area`; none when its middle left `display`.
fn placed(
    kept: Bounds<Pixels>,
    display: Bounds<Pixels>,
    area: Bounds<Pixels>,
) -> Option<Bounds<Pixels>> {
    let fitted = Bounds::new(kept.origin, fit(kept.size, Some(area.size)));
    display
        .contains(&kept.center())
        .then(|| inside(fitted, area))
}

/// `bounds` moved inside `area`, which holds its size.
fn inside(bounds: Bounds<Pixels>, area: Bounds<Pixels>) -> Bounds<Pixels> {
    let clamp =
        |at: Pixels, low: Pixels, side: Pixels, room: Pixels| at.min(low + room - side).max(low);
    let origin = point(
        clamp(
            bounds.origin.x,
            area.origin.x,
            bounds.size.width,
            area.size.width,
        ),
        clamp(
            bounds.origin.y,
            area.origin.y,
            bounds.size.height,
            area.size.height,
        ),
    );
    Bounds::new(origin, bounds.size)
}

/// `kept`, each side no wider than `room` where that is known.
fn fit(kept: Size<Pixels>, room: Option<Size<Pixels>>) -> Size<Pixels> {
    let side = |want: Pixels, side: Option<Pixels>| match side {
        Some(side) if side > px(0.) && want > side => {
            log::info!(
                "app: a kept side of {} px passes the screen's {}; the window takes it",
                f32::from(want),
                f32::from(side)
            );
            side
        }
        _ => want,
    };
    size(
        side(kept.width, room.map(|area| area.width)),
        side(kept.height, room.map(|area| area.height)),
    )
}

/// What a settled window keeps.
#[derive(Debug, PartialEq)]
enum Settled {
    /// Hidden or full screen: nothing.
    Nothing,
    /// That it is maximized; its kept size and place stay.
    Maximized,
    /// Its place and size, unmaximized.
    Bounds,
}

/// What a settled window writes to the settings.
#[derive(Debug, PartialEq)]
enum Kept {
    /// That it is maximized; its kept size and place stay.
    Maximized,
    /// Its size, and its place where its display is known, unmaximized.
    Bounds {
        width: f32,
        height: f32,
        place: Option<Place>,
    },
}

impl Kept {
    fn apply(&self, settings: &mut settings::Settings) {
        match self {
            Kept::Maximized => settings.window_maximized = true,
            Kept::Bounds {
                width,
                height,
                place,
            } => {
                settings.window_maximized = false;
                settings.window_width = *width;
                settings.window_height = *height;
                if place.is_some() {
                    settings.window_place = place.clone();
                }
            }
        }
    }
}

fn settled(visible: bool, maximized: bool, full_screen: bool) -> Settled {
    match (visible && !full_screen, maximized) {
        (false, _) => Settled::Nothing,
        (true, true) => Settled::Maximized,
        (true, false) => Settled::Bounds,
    }
}

/// Keeps the window's place and size once settled, or that it is maximized; nothing full screen or hidden.
fn keep_bounds(window: &mut Window, cx: &mut Context<Workspace>) {
    let settling: Rc<RefCell<Option<Task<()>>>> = Rc::default();
    let settle = move |window: &mut Window, cx: &mut Context<Workspace>| {
        let task = cx.spawn_in(window, async move |_, cx| {
            cx.background_executor().timer(SETTLE).await;
            // Read once settled: X11 marks a window maximized late, and unmaximized while hidden.
            let kept = cx.update(|window, cx| {
                match settled(
                    window.is_visible(),
                    window.is_maximized(),
                    window.is_fullscreen(),
                ) {
                    Settled::Nothing => {
                        log::debug!("app: the window is hidden or full screen; nothing is kept");
                        return Ok(());
                    }
                    Settled::Maximized => {
                        if !SettingsStore::get(cx).window_maximized {
                            log::info!("app: the window is maximized; kept so, its size stays");
                        }
                        return SettingsStore::update(cx, |settings| {
                            Kept::Maximized.apply(settings)
                        })
                        .context("app: the window's maximized state is not kept");
                    }
                    Settled::Bounds => {}
                }
                let bounds = window.window_bounds().get_bounds();
                let place = window.display(cx).and_then(|display| {
                    let at = bounds.origin - display.bounds().origin;
                    match display.uuid() {
                        Ok(id) => Some(Place {
                            display: id.to_string(),
                            x: f32::from(at.x).round(),
                            y: f32::from(at.y).round(),
                        }),
                        Err(error) => {
                            log::warn!("app: the window's display has no uuid: {error:#}");
                            None
                        }
                    }
                });
                let [width, height] =
                    [bounds.size.width, bounds.size.height].map(|side| f32::from(side).round());
                if SettingsStore::get(cx).window_maximized {
                    log::info!("app: the window is no longer maximized; kept so");
                }
                let kept = Kept::Bounds {
                    width,
                    height,
                    place: place.clone(),
                };
                SettingsStore::update(cx, |settings| kept.apply(settings)).with_context(|| {
                    format!("app: the window, {width} by {height} at {place:?}, is not kept")
                })
            });
            match kept {
                Ok(Ok(())) => {}
                Ok(Err(error)) => log::error!("{error:#}"),
                Err(_) => log::debug!("app: the window closed before its bounds settled"),
            }
        });
        settling.replace(Some(task));
    };
    let shown = settle.clone();
    cx.observe_window_bounds(window, move |_, window, cx| settle(window, cx))
        .detach();
    // Bounds skipped while hidden are read once it shows.
    cx.observe_window_visibility(window, move |_, visibility, window, cx| {
        if visibility.is_visible() {
            shown(window, cx);
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, WindowBounds, point, px, size};

    use super::{Kept, Settled, inside, named, opening, placed, settled};
    use crate::settings::{Place, Settings};

    fn area(x: f32, y: f32, width: f32, height: f32) -> Bounds<gpui::Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[test]
    fn a_place_whose_monitor_went_opens_nowhere() {
        let screen = area(0., 0., 1920., 1080.);
        let window = |x, y| area(x, y, 900., 600.);
        assert_eq!(placed(window(2500., 100.), screen, screen), None);
        assert_eq!(
            placed(window(400., -200.), screen, screen),
            Some(window(400., 0.))
        );
        assert_eq!(
            placed(window(400., 100.), screen, screen),
            Some(window(400., 100.))
        );
        let (display, visible) = (area(0., 0., 3008., 1269.), area(0., 30., 3008., 1148.));
        let tall = area(300., -600., 1200., 1269.);
        let fitted = area(300., 30., 1200., 1148.);
        assert_eq!(placed(tall, display, visible), Some(fitted));
    }

    #[test]
    fn a_window_opens_on_the_one_display_its_uuid_names() {
        let ids = |all: &[&str]| {
            all.iter()
                .map(|id| Some(id.to_string()))
                .collect::<Vec<_>>()
        };
        assert_eq!(named(&ids(&["a", "b"]), "b"), Some(1));
        assert_eq!(named(&ids(&["a"]), "z"), None);
        assert_eq!(
            named(&ids(&["0", "0"]), "0"),
            None,
            "X screens share a nil uuid"
        );
        assert_eq!(named(&[None, Some("b".into())], "b"), Some(1));
    }

    #[test]
    fn a_window_opens_inside_its_display() {
        let area = area(-2560., 25., 2560., 1415.);
        let kept = |x, y| {
            inside(
                super::Bounds::new(point(px(x), px(y)), size(px(900.), px(600.))),
                area,
            )
            .origin
        };
        assert_eq!(kept(-2000., 300.), point(px(-2000.), px(300.)));
        assert_eq!(kept(-2000., -300.), point(px(-2000.), px(25.)));
        assert_eq!(kept(-100., 1200.), point(px(-900.), px(840.)));
        assert_eq!(kept(-9000., 300.), point(px(-2560.), px(300.)));
    }

    #[test]
    fn a_settled_window_keeps_maximized_and_its_size_only_unmaximized() {
        assert_eq!(settled(true, true, false), Settled::Maximized);
        assert_eq!(settled(true, false, false), Settled::Bounds);
        assert_eq!(settled(true, true, true), Settled::Nothing);
        assert_eq!(settled(true, false, true), Settled::Nothing);
        assert_eq!(settled(false, true, false), Settled::Nothing);
        assert_eq!(settled(false, false, false), Settled::Nothing);
    }

    #[test]
    fn maximized_keeps_the_size_and_place_and_bounds_end_it() {
        let place = |x| {
            Some(Place {
                display: "d".into(),
                x,
                y: 40.,
            })
        };
        let mut settings = Settings {
            window_width: 1200.,
            window_height: 760.,
            window_place: place(100.),
            ..Settings::default()
        };
        let kept = |settings: &Settings| {
            (
                settings.window_maximized,
                settings.window_width,
                settings.window_height,
                settings.window_place.clone(),
            )
        };
        Kept::Maximized.apply(&mut settings);
        assert_eq!(kept(&settings), (true, 1200., 760., place(100.)));
        let bounds = |width, height, place| Kept::Bounds {
            width,
            height,
            place,
        };
        bounds(900., 600., place(300.)).apply(&mut settings);
        assert_eq!(kept(&settings), (false, 900., 600., place(300.)));
        Kept::Maximized.apply(&mut settings);
        bounds(800., 500., None).apply(&mut settings);
        assert_eq!(
            kept(&settings),
            (false, 800., 500., place(300.)),
            "a display with no uuid leaves the place"
        );
    }

    #[test]
    fn a_window_left_maximized_opens_maximized_over_its_kept_bounds() {
        let kept = area(100., 50., 1200., 760.);
        assert_eq!(opening(kept, true), WindowBounds::Maximized(kept));
        assert_eq!(opening(kept, false), WindowBounds::Windowed(kept));
    }
}
