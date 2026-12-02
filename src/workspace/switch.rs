//! Switch session: a palette of the sessions, which shows the one picked.

use ely_gpui_component::{forms::Choice, navigation::QuickSwitcher};
use gpui::{Context, SharedString};

use super::Workspace;

gpui::actions!(elyterminal, [SwitchSession]);

/// Which palette is open.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Palette {
    Commands,
    Sessions,
}

impl Workspace {
    /// Closes `palette` if it is the open one.
    pub(super) fn close_palette(&mut self, palette: Palette, cx: &mut Context<Self>) {
        if self.palette == Some(palette) {
            self.palette = None;
            cx.notify();
        }
    }

    /// The switcher while open: the shown session first, then the rest in row order.
    pub(super) fn switcher(&self, cx: &mut Context<Self>) -> Option<QuickSwitcher> {
        if self.palette != Some(Palette::Sessions) {
            return None;
        }
        let count = self.sessions.len();
        let items = (0..count).map(|step| {
            let at = (self.active + step) % count;
            let session = &self.sessions[at];
            let id = session.terminal().entity_id().to_string();
            Choice::new(id, session.named().to_string()).note((at + 1).to_string())
        });
        let (closer, this) = (cx.entity(), cx.entity());
        let switcher = QuickSwitcher::new("switch-session", items, move |_, cx| {
            closer.update(cx, |this, cx| this.close_palette(Palette::Sessions, cx))
        });
        Some(switcher.on_switch(move |id: &SharedString, window, cx| {
            this.update(cx, |this, cx| {
                let at = this
                    .sessions
                    .iter()
                    .position(|s| s.terminal().entity_id().to_string() == **id);
                let Some(at) = at else {
                    return log::warn!("app: the switcher picked a session that closed");
                };
                log::info!("app: session {} from the switcher", at + 1);
                this.select(at, window, cx);
            })
        }))
    }
}
