//! What of Ely shows on X11: Mutter lifts every override-redirect window over the managed ones, so a window raised over the main one is cut out of her shape, not stacked over her.

use std::{collections::HashSet, thread::JoinHandle};

use anyhow::{Context as _, bail};
use x11rb::{
    connection::{Connection as _, RequestConnection as _},
    protocol::{
        Event,
        shape::{self, ConnectionExt as _, SK, SO},
        xproto::{
            Atom, AtomEnum, ChangeWindowAttributesAux, ClipOrdering, ConnectionExt as _, EventMask,
            MapState, Rectangle,
        },
    },
    rust_connection::RustConnection,
};

/// A box on the root: x, y, width and height.
type Rect = [i32; 4];

/// Her window and the main one on a connection of their own, with the atoms naming the window manager's stack and the frames round its windows.
struct Covers {
    connection: RustConnection,
    root: u32,
    pet: u32,
    main: u32,
    stacking: Atom,
    server: Atom,
    client: Atom,
}

/// Cuts from her shape, on a thread and a connection of its own, each window the window manager stacks over the main one, at each change of the root's stack or of a window on it, until her window goes.
pub(super) fn watch(display: Option<&str>, pet: u32, main: u32) -> anyhow::Result<JoinHandle<()>> {
    let covers = Covers::new(display, pet, main)?;
    let mask = EventMask::SUBSTRUCTURE_NOTIFY | EventMask::PROPERTY_CHANGE;
    let aux = ChangeWindowAttributesAux::new().event_mask(mask);
    (covers
        .connection
        .change_window_attributes(covers.root, &aux)?
        .check())
    .context("pet: the root's windows are not watched")?;
    let thread = std::thread::Builder::new().name("pet-cover".into());
    let watching = thread
        .spawn(move || covers.run())
        .context("pet: the cover watch does not start")?;
    log::info!("pet: windows the window manager stacks over the main one cover her");
    Ok(watching)
}

impl Covers {
    fn new(display: Option<&str>, pet: u32, main: u32) -> anyhow::Result<Self> {
        let (connection, screen) = x11rb::connect(display).context("pet: no X server to watch")?;
        if (connection.extension_information(shape::X11_EXTENSION_NAME)?).is_none() {
            bail!("pet: the X server has no SHAPE, so windows over the main one cannot cover her");
        }
        let root = connection.setup().roots[screen].root;
        let atom = |name: &[u8]| -> anyhow::Result<Atom> {
            Ok((connection.intern_atom(false, name)?.reply())
                .with_context(|| format!("pet: the atom {}", String::from_utf8_lossy(name)))?
                .atom)
        };
        let (stacking, server, client) = (
            atom(b"_NET_CLIENT_LIST_STACKING")?,
            atom(b"_NET_FRAME_EXTENTS")?,
            atom(b"_GTK_FRAME_EXTENTS")?,
        );
        Ok(Self {
            connection,
            root,
            pet,
            main,
            stacking,
            server,
            client,
        })
    }

    fn run(self) {
        let (mut last, mut told, mut followed) = (None, false, HashSet::new());
        loop {
            self.follow(&mut followed);
            self.cut(&mut last, &mut told);
            let mut moved = false;
            while !moved {
                let (mut gone, mut next) = (false, self.connection.wait_for_event().map(Some));
                while let Ok(Some(event)) = next {
                    if let Event::DestroyNotify(went) = &event {
                        gone |= went.window == self.pet;
                        // The server gives a gone window's id out again, and the new window is not followed yet.
                        followed.remove(&went.window);
                    }
                    moved |= self.moves(&event);
                    next = self.connection.poll_for_event();
                }
                if let Err(error) = next {
                    return log::error!("pet: the cover watch ends: {error}");
                }
                if gone {
                    return log::info!("pet: her window went; the cover watch ends");
                }
            }
        }
    }

    /// Whether `event` can change what covers her: any but a change of a property she does not read.
    fn moves(&self, event: &Event) -> bool {
        let read = [self.stacking, self.server, self.client];
        !matches!(event, Event::PropertyNotify(it) if !read.contains(&it.atom))
    }

    /// Follows the properties and moves of each window the window manager stacks, as it comes into the stack.
    fn follow(&self, followed: &mut HashSet<u32>) {
        let stack = match self.stack() {
            Ok(stack) => stack.unwrap_or_default(),
            Err(error) => return log::warn!("pet: the stack is not followed this time: {error:#}"),
        };
        followed.retain(|window| stack.contains(window));
        let mask = EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY;
        let aux = ChangeWindowAttributesAux::new().event_mask(mask);
        let fresh: Vec<u32> = (stack.into_iter())
            .filter(|window| !followed.contains(window))
            .collect();
        for window in fresh {
            let select = (self.connection).change_window_attributes(window, &aux);
            match select
                .map_err(anyhow::Error::from)
                .and_then(|it| Ok(it.check()?))
            {
                Ok(()) => drop(followed.insert(window)),
                Err(error) => log::debug!("pet: window {window:#x} is not followed: {error:#}"),
            }
        }
    }

    /// The windows the window manager stacks, bottom to top; none where it names no stack.
    fn stack(&self) -> anyhow::Result<Option<Vec<u32>>> {
        let stack = (self.connection)
            .get_property(
                false,
                self.root,
                self.stacking,
                AtomEnum::WINDOW,
                0,
                1 << 16,
            )?
            .reply()
            .context("pet: the window manager's stack")?;
        Ok(stack.value32().map(Iterator::collect))
    }

    /// Sets her shape to what of her box no window over the main one covers, when it changed.
    fn cut(&self, last: &mut Option<Vec<Rect>>, told: &mut bool) {
        let shown = match self.shown() {
            Ok(Some(shown)) => shown,
            Ok(None) => {
                if last.is_some() {
                    let unset = (self.connection).shape_mask(
                        SO::SET,
                        SK::BOUNDING,
                        self.pet,
                        0,
                        0,
                        x11rb::NONE,
                    );
                    if let Err(error) = unset
                        .map_err(anyhow::Error::from)
                        .and_then(|it| Ok(it.check()?))
                    {
                        return log::error!("pet: her shape does not clear: {error:#}");
                    }
                    *last = None;
                }
                if !*told {
                    log::info!(
                        "pet: the window manager names no stack or no main window in it, so nothing cuts her"
                    );
                    *told = true;
                }
                return;
            }
            Err(error) => return log::warn!("pet: her cover is not read this time: {error:#}"),
        };
        if last.as_ref() == Some(&shown) {
            return;
        }
        // Mutter takes a shape of no boxes for no shape, so nothing showing is one box outside her.
        let outside = [[-1, -1, 1, 1]];
        let boxes = if shown.is_empty() {
            &outside[..]
        } else {
            &shown
        };
        let boxes: Vec<Rectangle> = (boxes.iter())
            .map(|&[x, y, width, height]| Rectangle {
                x: x as i16,
                y: y as i16,
                width: width as u16,
                height: height as u16,
            })
            .collect();
        let set = (self.connection).shape_rectangles(
            SO::SET,
            SK::BOUNDING,
            ClipOrdering::UNSORTED,
            self.pet,
            0,
            0,
            &boxes,
        );
        match set
            .map_err(anyhow::Error::from)
            .and_then(|it| Ok(it.check()?))
        {
            Ok(()) => log::debug!("pet: {} boxes of her show", shown.len()),
            Err(error) => return log::error!("pet: her shape does not set: {error:#}"),
        }
        *last = Some(shown);
        *told = false;
    }

    /// What of her box shows, in her window's pixels; none where the window manager names no stack or the main window in it.
    fn shown(&self) -> anyhow::Result<Option<Vec<Rect>>> {
        let Some(stack) = self.stack()? else {
            return Ok(None);
        };
        let Some(at) = stack.iter().position(|&window| window == self.main) else {
            return Ok(None);
        };
        let her = (self.connection.get_geometry(self.pet)?.reply()).context("pet: her box")?;
        let her = [her.x, her.y, her.width as i16, her.height as i16].map(i32::from);
        let covers: Vec<Rect> = (stack[at + 1..].iter())
            .filter_map(|&window| match self.cover(window) {
                Ok(cover) => cover,
                Err(error) => {
                    log::debug!("pet: window {window:#x} does not read: {error:#}");
                    None
                }
            })
            .collect();
        let local = |[x, y, width, height]: Rect| [x - her[0], y - her[1], width, height];
        Ok(Some(
            uncovered(her, &covers).into_iter().map(local).collect(),
        ))
    }

    /// What `window` shows on the root while mapped: its box, with the frame a window manager draws round it, less the shadow its own frame casts.
    fn cover(&self, window: u32) -> anyhow::Result<Option<Rect>> {
        let state = self.connection.get_window_attributes(window)?.reply()?;
        if state.map_state != MapState::VIEWABLE || state.override_redirect {
            return Ok(None);
        }
        let size = self.connection.get_geometry(window)?.reply()?;
        let at = (self.connection)
            .translate_coordinates(window, self.root, 0, 0)?
            .reply()?;
        let mut cover = [at.dst_x, at.dst_y].map(i64::from);
        let mut size = [size.width, size.height].map(i64::from);
        for (atom, sign) in [(self.server, 1), (self.client, -1)] {
            if let Some([left, right, top, bottom]) = self.extents(window, atom)? {
                cover = [cover[0] - sign * left, cover[1] - sign * top];
                size = [
                    size[0] + sign * (left + right),
                    size[1] + sign * (top + bottom),
                ];
            }
        }
        let [x, y, width, height] = [cover[0], cover[1], size[0], size[1]];
        anyhow::ensure!(
            width > 0 && height > 0,
            "it shows a box of {width}x{height}"
        );
        let fit = |v: i64| i32::try_from(v).with_context(|| format!("it runs to {v}"));
        fit(x + width)?;
        fit(y + height)?;
        Ok(Some([fit(x)?, fit(y)?, fit(width)?, fit(height)?]))
    }

    /// A frame's left, right, top and bottom widths, as `atom` names them on `window`.
    fn extents(&self, window: u32, atom: Atom) -> anyhow::Result<Option<[i64; 4]>> {
        let reply = (self.connection)
            .get_property(false, window, atom, AtomEnum::CARDINAL, 0, 5)?
            .reply()?;
        let Some(widths) = reply.value32() else {
            return Ok(None);
        };
        let widths: Vec<i64> = widths.map(i64::from).collect();
        let count = widths.len();
        let widths = widths
            .try_into()
            .map_err(|_| anyhow::anyhow!("its frame names {count} widths"));
        Ok(Some(widths?))
    }
}

/// The parts of `her` that no box in `covers` overlaps.
fn uncovered(her: Rect, covers: &[Rect]) -> Vec<Rect> {
    covers.iter().fold(vec![her], |pieces, cover| {
        (pieces.into_iter())
            .flat_map(|piece| less(piece, *cover))
            .collect()
    })
}

/// The bands of `piece` above, below, left of and right of `cover`, empty ones left out.
fn less([x, y, width, height]: Rect, [cx, cy, cw, ch]: Rect) -> Vec<Rect> {
    let (right, bottom) = (x + width, y + height);
    let (top, low) = (cy.clamp(y, bottom), (cy + ch).clamp(y, bottom));
    let (west, east) = (cx.clamp(x, right), (cx + cw).clamp(x, right));
    if top >= low || west >= east {
        return vec![[x, y, width, height]];
    }
    let bands = [
        [x, y, width, top - y],
        [x, low, width, bottom - low],
        [x, top, west - x, low - top],
        [east, top, right - east, low - top],
    ];
    bands
        .into_iter()
        .filter(|&[_, _, w, h]| w > 0 && h > 0)
        .collect()
}

#[cfg(test)]
mod tests;
