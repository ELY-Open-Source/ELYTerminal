use std::time::Instant;

use ely_gpui_component::{
    primitives::{Icon, IconName, Tooltip},
    theme::{ActiveTheme, IconSize, Radius},
};
use gpui::{Context, IntoElement, MouseButton, div, prelude::*};

use super::Workspace;
use crate::sessions;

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

impl Workspace {
    /// Each session's mark and bell, else a terminal, in the list's order, the shown one selected, its name on hover; a click shows it.
    pub(super) fn strip(&self, now: Instant, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = &theme.colors;
        let side = theme.icon_size(IconSize::Xl);
        let marks = self.sessions.iter().enumerate().map(|(index, session)| {
            let workspace = cx.entity();
            div()
                .id(("strip", session.id.as_u64() as usize))
                .flex()
                .items_center()
                .justify_center()
                .min_w(side)
                .min_h(side)
                .p_1()
                .rounded(theme.radius(Radius::Md))
                .cursor_pointer()
                .map(|mark| {
                    if index == self.active {
                        mark.bg(colors.active)
                    } else {
                        mark.hover(|style| style.bg(colors.hover))
                    }
                })
                .tooltip(Tooltip::text(session.named().to_string()))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_, window, cx| {
                    workspace.update(cx, |this, cx| this.select(index, window, cx))
                })
                .child(match sessions::signs(session, now, false, cx) {
                    Some(signs) => signs.into_any_element(),
                    None => Icon::new(IconName::Terminal)
                        .size(IconSize::Xl)
                        .color(colors.fg_muted)
                        .into_any_element(),
                })
        });
        div()
            .id("session-strip")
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
}
