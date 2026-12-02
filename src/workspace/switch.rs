//! Switch session: a palette that shows the session picked.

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
            log::info!("app: a palette closes");
            self.palette = None;
            cx.notify();
        }
    }

    /// Logs session `index` shown and closes an open palette.
    pub(super) fn settle(&mut self, index: usize) {
        log::debug!("app: session {} shown", index + 1);
        if self.palette.take().is_some() {
            log::info!("app: a palette closes as session {} shows", index + 1);
        }
    }

    /// The switcher: the shown session first, then row order.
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
