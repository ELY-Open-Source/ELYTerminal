use std::time::Instant;

use ely_gpui_component::{
    primitives::{FocusRing, Icon, IconName, Tooltip},
    theme::{ActiveTheme, ControlSize, IconSize, Radius},
};
use gpui::{Context, EntityId, IntoElement, MouseButton, Role, div, prelude::*};

use super::Workspace;
use crate::sessions::{self, Slot};

/// What stands at the window's left: the sessions column, the strip of marks, or neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Column,
    Strip,
    Neither,
}

/// The left as `show_sessions` and `session_strip` choose it.
pub fn chosen(show_sessions: bool, session_strip: bool) -> Left {
    match (show_sessions, session_strip) {
        (true, _) => Left::Column,
        (false, true) => Left::Strip,
        (false, false) => Left::Neither,
    }
}

/// Where the session `id`, drawn at `index`, stands in `ids` now; none once it is gone.
pub fn shown_by(ids: &[EntityId], (index, id): (usize, EntityId)) -> Option<usize> {
    if ids.get(index) == Some(&id) {
        Some(index)
    } else {
        ids.iter().position(|each| *each == id)
    }
}

impl Workspace {
    /// Each session's mark and bell, else a terminal, in the list's order, the shown one selected, its name on hover; a click or Enter shows it.
    pub(super) fn strip(&self, now: Instant, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = &theme.colors;
        let side = theme.control_height(ControlSize::Lg);
        let marks = self.sessions.iter().enumerate().map(|(index, session)| {
            let workspace = cx.entity();
            let (id, active) = (session.id, index == self.active);
            let name = session.named().to_string();
            div()
                .id(("strip", id.as_u64() as usize))
                .role(Role::ListItem)
                .aria_label(name.clone())
                .aria_selected(active)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(side)
                .overflow_hidden()
                .rounded(theme.radius(Radius::Md))
                .border_1()
                .border_color(gpui::transparent_black())
                .cursor_pointer()
                .tab_index(0)
                .focus_ring(cx)
                .map(|mark| {
                    if active {
                        mark.bg(colors.active)
                    } else {
                        mark.hover(|style| style.bg(colors.hover))
                    }
                })
                .tooltip(Tooltip::text(name))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_, window, cx| {
                    workspace.update(cx, |this, cx| {
                        let ids: Vec<EntityId> = this.sessions.iter().map(|each| each.id).collect();
                        match shown_by(&ids, (index, id)) {
                            Some(found) => this.select(found, window, cx),
                            None => log::info!(
                                "app: the strip's session {id} is gone; the click does nothing"
                            ),
                        }
                    })
                })
                .child(match sessions::signs(session, now, Slot::Strip, cx) {
                    Some(signs) => signs.into_any_element(),
                    None => Icon::new(IconName::Terminal)
                        .size(IconSize::Xl)
                        .color(colors.fg_muted)
                        .into_any_element(),
                })
        });
        div()
            .id("session-strip")
            .role(Role::List)
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .gap_0p5()
            .p_1()
            .children(marks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_column_shows_the_strip_only_when_its_setting_is_on() {
        assert_eq!(chosen(true, false), Left::Column);
        assert_eq!(
            chosen(true, true),
            Left::Column,
            "a shown column takes the left"
        );
        assert_eq!(chosen(false, false), Left::Neither);
        assert_eq!(chosen(false, true), Left::Strip);
    }

    #[test]
    fn a_strip_click_finds_its_session_after_an_earlier_one_left() {
        let [a, b, c] = [1u64, 2, 3].map(EntityId::from);
        let after = [b, c];
        assert_eq!(shown_by(&after, (1, b)), Some(0), "b moved up when a left");
        assert_eq!(shown_by(&after, (2, c)), Some(1));
        assert_eq!(shown_by(&after, (0, a)), None, "a is gone");
        assert_eq!(shown_by(&[a, b, c], (1, b)), Some(1));
    }
}
