//! Switch session: a palette that shows the session picked.

use ely_gpui_component::{forms::Choice, navigation::QuickSwitcher};
use gpui::{
    App, Context, Div, EntityId, FocusHandle, InteractiveElement, IntoElement, KeyContext,
    Keystroke, ParentElement, SharedString, Styled, Subscription, Window, div,
};

use super::Workspace;
use crate::{
    keymap::{self, PLACES},
    menus::OS,
    settings::SettingsStore,
};

gpui::actions!(elyterminal, [SwitchSession, OpenCommands]);

/// Which palette is open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Palette {
    Commands,
    Sessions,
}

/// The open palette, and focus that closes it.
pub(super) struct Palettes {
    pub(super) open: Option<Palette>,
    /// The switcher's rows, kept as it opened.
    rows: Vec<(EntityId, SharedString)>,
    focus: [FocusHandle; 2],
    _left: [Subscription; 2],
    _lost: Subscription,
}

impl Palettes {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let focus = [cx.focus_handle(), cx.focus_handle()];
        // A window turning inactive counts as a focus out too.
        let left = [Palette::Commands, Palette::Sessions].map(|palette| {
            cx.on_focus_out(
                &focus[palette as usize],
                window,
                move |this, _, window, cx| {
                    this.close_palette(palette, cx);
                    // Focus out runs while drawing, so redraw after it.
                    cx.defer_in(window, |_, window, _| window.refresh());
                },
            )
        });
        // Ely's root takes lost focus first; then the terminal.
        let lost = cx.on_focus_lost(window, |this, window, cx| {
            this.watch_keys(true, window, cx);
        });
        Self {
            open: None,
            rows: Vec::new(),
            focus,
            _left: left,
            _lost: lost,
        }
    }

    /// `element` inside `palette`'s focus, closed once left.
    pub(super) fn hold(&self, palette: Palette, element: impl IntoElement) -> Div {
        let focus = &self.focus[palette as usize];
        div().absolute().inset_0().track_focus(focus).child(element)
    }
}

/// `rows` from `active` on, round the end.
fn from_shown<T: Clone>(rows: &[T], active: usize) -> Vec<T> {
    let (before, after) = rows.split_at(active.min(rows.len()));
    [after, before].concat()
}

/// Where the window's focus stands once a frame is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    /// On nothing, or on an element the frame lacks.
    Nowhere,
    /// On the workspace's root, as after Ely's root took it.
    Root,
    /// On an element drawn: a terminal, a field, a dialog.
    Elsewhere,
}

/// Whether the terminal takes stray keys; `lost`: focus left.
fn takes(palette: bool, held: Held, lost: bool) -> bool {
    !palette
        && match held {
            Held::Nowhere => true,
            Held::Root => lost,
            Held::Elsewhere => false,
        }
}

/// How a kept row's session is reached.
#[derive(Debug, PartialEq)]
enum Reach {
    Keys(Vec<String>),
    /// Its place among those live now, as no key shows it.
    Place(String),
    Closed,
}

/// How `id` among `live` is reached, `keys` naming a command's own.
fn reach<T: PartialEq>(id: &T, live: &[T], keys: impl Fn(&str) -> Vec<String>) -> Reach {
    let Some(at) = live.iter().position(|live| live == id) else {
        return Reach::Closed;
    };
    let place = (at + 1).to_string();
    let keys = match at {
        at if at < PLACES => keys(&format!("session_{place}")),
        at if at + 1 == live.len() => keys("last_session"),
        _ => Vec::new(),
    };
    if keys.is_empty() {
        Reach::Place(place)
    } else {
        Reach::Keys(keys)
    }
}

/// The keys that run command `name` while the filter is focused, which takes its own first.
fn usable(name: &str, cx: &App) -> Vec<String> {
    let commands = keymap::commands();
    let command = (commands.iter().find(|command| command.name == name))
        .expect("the table names each place and the last");
    let action = command.action();
    let stack = [super::CONTEXT, "ElyInput"]
        .map(|context| KeyContext::parse(context).expect("a context's name parses"));
    let keymap = cx.key_bindings();
    let mut keys = command.keys(&SettingsStore::get(cx).shortcuts, &commands);
    keys.retain(|key| {
        let stroke = Keystroke::parse_with_os(key, OS).expect("the settings checked the key");
        let (bindings, _) = keymap.borrow().bindings_for_input(&[stroke], &stack);
        (bindings.first()).is_some_and(|binding| binding.action().partial_eq(&*action))
    });
    keys
}

impl Workspace {
    /// Opens `palette`, closing the other.
    pub(super) fn open_palette(&mut self, palette: Palette, cx: &mut Context<Self>) {
        if self.palette.open == Some(palette) {
            return;
        }
        log::info!("app: the {palette:?} palette opens");
        self.palette.open = Some(palette);
        // Rows kept, so none shifts under the highlight.
        self.palette.rows = match palette {
            Palette::Commands => Vec::new(),
            Palette::Sessions => {
                let rows: Vec<_> = (self.sessions.iter())
                    .map(|session| (session.id, SharedString::from(session.named().to_string())))
                    .collect();
                from_shown(&rows, self.active)
            }
        };
        cx.notify();
    }

    /// Closes `palette` if open.
    pub(super) fn close_palette(&mut self, palette: Palette, cx: &mut Context<Self>) {
        if self.palette.open != Some(palette) {
            return;
        }
        log::info!("app: a palette closes");
        self.palette.open = None;
        self.palette.rows.clear();
        cx.notify();
    }

    /// Shows session `at` for its key, closing the switcher first, so its terminal takes the keys.
    pub(super) fn jump(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.close_palette(Palette::Sessions, cx);
        self.select(at, window, cx);
    }

    /// The terminal takes the keys, unless a palette holds them.
    pub(super) fn hand_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.open.is_some() {
            log::info!("app: the open palette keeps the keys until it closes");
        } else if let Some(session) = self.sessions.get(self.active) {
            let focus = gpui::Focusable::focus_handle(session.terminal(), cx);
            window.focus(&focus, cx);
        }
    }

    /// Once this frame is drawn, settles keys nothing holds.
    pub(super) fn watch_keys(&self, lost: bool, window: &Window, cx: &mut Context<Self>) {
        cx.defer_in(window, move |this, window, cx| {
            this.settle_keys(lost, window, cx)
        });
    }

    /// Gives the shown terminal keys no drawn element holds.
    fn settle_keys(&mut self, lost: bool, window: &mut Window, cx: &mut Context<Self>) {
        let held = match window.focused(cx) {
            Some(focused) if focused == self.focus => Held::Root,
            Some(focused) if focused.is_rendered(window) => Held::Elsewhere,
            _ => Held::Nowhere,
        };
        if !takes(self.palette.open.is_some(), held, lost) {
            return;
        }
        let Some(session) = self.sessions.get(self.active) else {
            return;
        };
        let focus = gpui::Focusable::focus_handle(session.terminal(), cx);
        if focus.is_focused(window) {
            return;
        }
        log::info!("app: the keys were held {held:?}; the shown terminal takes them");
        window.focus(&focus, cx);
    }

    /// The switcher over the rows kept as it opened.
    pub(super) fn switcher(&self, cx: &mut Context<Self>) -> Option<QuickSwitcher> {
        if self.palette.open != Some(Palette::Sessions) {
            return None;
        }
        let live: Vec<EntityId> = self.sessions.iter().map(|session| session.id).collect();
        let items = self.palette.rows.iter().map(|(id, name)| {
            let row = Choice::new(id.to_string(), name.clone());
            match reach(id, &live, |name| usable(name, cx)) {
                Reach::Keys(keys) => keys.into_iter().fold(row, Choice::keys),
                Reach::Place(place) => row.note(place),
                Reach::Closed => row.note("×"),
            }
        });
        let (closer, this) = (cx.entity(), cx.entity());
        let switcher = QuickSwitcher::new("switch-session", items, move |_, cx| {
            closer.update(cx, |this, cx| this.close_palette(Palette::Sessions, cx))
        });
        Some(switcher.on_switch(move |id: &SharedString, window, cx| {
            this.update(cx, |this, cx| {
                let at = this.sessions.iter().position(|s| s.id.to_string() == **id);
                let Some(at) = at else {
                    return log::warn!("app: the switcher picked a session that closed");
                };
                log::info!("app: session {} from the switcher", at + 1);
                this.select(at, window, cx);
            })
        }))
    }
}

#[cfg(test)]
mod opened;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_start_at_the_shown_session_and_wrap() {
        assert_eq!(from_shown(&[1, 2, 3, 4], 2), [3, 4, 1, 2]);
        assert_eq!(from_shown(&[1, 2, 3], 0), [1, 2, 3]);
        assert_eq!(from_shown(&[1], 0), [1]);
    }

    #[test]
    fn a_kept_row_holds_its_place_when_a_session_exits() {
        let kept = from_shown(&["a", "b", "c", "d"], 1);
        // "c" exits: the rows stay, only their ends change.
        let live = ["a", "b", "d"];
        let reached: Vec<_> = (kept.iter()).map(|id| reach(id, &live, named)).collect();
        assert_eq!(kept, ["b", "c", "d", "a"]);
        let [first, second, third] = ["session_1", "session_2", "session_3"].map(by);
        assert_eq!(reached, [second, Reach::Closed, third, first]);
    }

    /// Stands for a command's keys by its name.
    fn named(name: &str) -> Vec<String> {
        vec![name.to_string()]
    }

    fn by(name: &str) -> Reach {
        Reach::Keys(named(name))
    }

    #[test]
    fn a_row_shows_the_keys_of_the_command_that_reaches_it() {
        let live: Vec<usize> = (1..=10).collect();
        for place in 1..=8 {
            assert_eq!(reach(&place, &live, named), by(&format!("session_{place}")));
        }
        assert_eq!(reach(&9, &live, named), Reach::Place("9".into()));
        assert_eq!(reach(&10, &live, named), by("last_session"));
        let none = |_: &str| Vec::new();
        assert_eq!(reach(&2, &live, none), Reach::Place("2".into()));
    }

    #[test]
    fn keys_nothing_holds_go_to_the_shown_terminal() {
        // A dialog's close refocused a gone palette.
        assert!(takes(false, Held::Nowhere, false));
        assert!(takes(false, Held::Nowhere, true));
        // The focused pane exited, and Ely's root took the focus.
        assert!(takes(false, Held::Root, true));
    }

    #[test]
    fn keys_an_element_holds_stay_there() {
        // A press on the chrome left focus on the root.
        assert!(!takes(false, Held::Root, false));
        // A dialog or field keeps its focus.
        assert!(!takes(false, Held::Elsewhere, false));
        assert!(!takes(false, Held::Elsewhere, true));
    }

    #[test]
    fn an_open_palette_keeps_the_keys() {
        for held in [Held::Nowhere, Held::Root, Held::Elsewhere] {
            assert!(!takes(true, held, false), "{held:?}");
            assert!(!takes(true, held, true), "{held:?} after a loss");
        }
    }
}
