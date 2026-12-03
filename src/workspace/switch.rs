//! Switch session: a palette that shows the session picked.

use ely_gpui_component::{forms::Choice, navigation::QuickSwitcher};
use gpui::{
    Context, Div, EntityId, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    SharedString, Styled, Subscription, Window, div,
};

use super::Workspace;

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
    /// An exit's keys wait for the palette's close.
    owed: bool,
    focus: [FocusHandle; 2],
    _left: [Subscription; 2],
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
                    this.close_palette(palette, true, window, cx);
                    // Focus out runs while drawing, so redraw after it.
                    cx.defer_in(window, |_, window, _| window.refresh());
                },
            )
        });
        Self {
            open: None,
            rows: Vec::new(),
            owed: false,
            focus,
            _left: left,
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

/// Owed keys go on, unless a dialog took the focus.
fn owed(owed: bool, elsewhere: bool) -> bool {
    owed && !elsewhere
}

/// A kept row's place among `live` now, or a cross.
fn note<T: PartialEq>(id: &T, live: &[T]) -> String {
    match live.iter().position(|live| live == id) {
        Some(at) => (at + 1).to_string(),
        None => "×".to_string(),
    }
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

    /// Closes `palette` if open; `left` when its focus went elsewhere.
    pub(super) fn close_palette(
        &mut self,
        palette: Palette,
        left: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.open != Some(palette) {
            return;
        }
        log::info!("app: a palette closes");
        self.palette.open = None;
        self.palette.rows.clear();
        let held = &self.palette.focus[palette as usize];
        let elsewhere = left && window.focused(cx).is_some() && !held.contains_focused(window, cx);
        if owed(self.palette.owed, elsewhere) {
            self.owed_keys(window, cx);
        } else if elsewhere && self.palette.owed {
            log::info!("app: owed keys wait for the dialog that took the focus");
        }
        cx.notify();
    }

    /// Hands on keys an exit under a palette owes.
    pub(super) fn owed_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.palette.owed) {
            self.hand_keys(window, cx);
        }
    }

    /// Gives the shown terminal the keys, after an open palette.
    pub(super) fn hand_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.open.is_some() {
            log::info!("app: the open palette keeps the keys until it closes");
            self.palette.owed = true;
        } else if let Some(session) = self.sessions.get(self.active) {
            let focus = gpui::Focusable::focus_handle(session.terminal(), cx);
            window.focus(&focus, cx);
        }
    }

    /// The switcher over the rows kept as it opened.
    pub(super) fn switcher(&self, cx: &mut Context<Self>) -> Option<QuickSwitcher> {
        if self.palette.open != Some(Palette::Sessions) {
            return None;
        }
        let live: Vec<EntityId> = self.sessions.iter().map(|session| session.id).collect();
        let items = (self.palette.rows.iter())
            .map(|(id, name)| Choice::new(id.to_string(), name.clone()).note(note(id, &live)));
        let (closer, this) = (cx.entity(), cx.entity());
        let switcher = QuickSwitcher::new("switch-session", items, move |window, cx| {
            closer.update(cx, |this, cx| {
                this.close_palette(Palette::Sessions, false, window, cx)
            })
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
        // "c" exits: the rows stay, only its note changes.
        let live = ["a", "b", "d"];
        let notes: Vec<_> = kept.iter().map(|id| note(id, &live)).collect();
        assert_eq!(kept, ["b", "c", "d", "a"]);
        assert_eq!(notes, ["2", "×", "3", "1"]);
    }

    #[test]
    fn owed_keys_stay_with_a_dialog_the_focus_went_to() {
        assert!(owed(true, false), "focus inside the palette or nowhere");
        assert!(!owed(true, true), "a quit's dialog took the focus");
        assert!(!owed(false, false), "nothing owed");
    }
}
