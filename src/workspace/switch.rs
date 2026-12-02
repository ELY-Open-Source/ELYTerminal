//! Switch session: a palette that shows the session picked.

use ely_gpui_component::{forms::Choice, navigation::QuickSwitcher};
use gpui::{
    Context, Div, FocusHandle, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, Subscription, Window, div,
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
                    this.close_palette(palette, cx);
                    // Focus out runs while drawing, so redraw after it.
                    cx.defer_in(window, |_, window, _| window.refresh());
                },
            )
        });
        Self {
            open: None,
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

impl Workspace {
    /// Opens `palette`, closing the other.
    pub(super) fn open_palette(&mut self, palette: Palette, cx: &mut Context<Self>) {
        log::info!("app: the {palette:?} palette opens");
        self.palette.open = Some(palette);
        cx.notify();
    }

    /// Closes `palette` if it is the open one.
    pub(super) fn close_palette(&mut self, palette: Palette, cx: &mut Context<Self>) {
        if self.palette.open == Some(palette) {
            log::info!("app: a palette closes");
            self.palette.open = None;
            cx.notify();
        }
    }

    /// The switcher: the shown session first, then row order.
    pub(super) fn switcher(&self, cx: &mut Context<Self>) -> Option<QuickSwitcher> {
        if self.palette.open != Some(Palette::Sessions) {
            return None;
        }
        let count = self.sessions.len();
        let items = (0..count).map(|step| {
            let at = (self.active + step) % count;
            let session = &self.sessions[at];
            let id = session.id.to_string();
            Choice::new(id, session.named().to_string()).note((at + 1).to_string())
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
