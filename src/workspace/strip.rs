use std::{ops::Range, time::Instant};

use ely_gpui_component::{
    primitives::{FocusRing, Icon, IconName, Tooltip},
    theme::{ActiveTheme, ControlSize, IconSize, Radius},
};
use gpui::{
    ClickEvent, Context, EntityId, IntoElement, MouseButton, Pixels, Role, ScrollHandle, Window,
    canvas, div, prelude::*,
};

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

/// The item to scroll into view: `wanted` of `count`, unless it already stands whole in `whole`.
pub fn reveal(wanted: Option<usize>, count: usize, whole: Range<usize>) -> Option<usize> {
    wanted.filter(|&index| index < count && !whole.contains(&index))
}

/// What the strip last scrolled for: the item holding the keys and the session shown, each with its place, and the strip's own height as laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub focused: Option<(EntityId, usize)>,
    pub shown: Option<(EntityId, usize)>,
    pub view: Pixels,
}

/// The item to bring into view as `now` follows `last`: the one holding the keys once it, its place or the view changes, else the shown one once it, its place or the view changes.
pub fn wanted(last: &Seen, now: &Seen) -> Option<usize> {
    let resized = last.view != now.view;
    match now.focused {
        Some((_, index)) if resized || last.focused != now.focused => Some(index),
        _ if resized || last.shown != now.shown => now.shown.map(|(_, index)| index),
        _ => None,
    }
}

/// The items standing whole in the strip's view, as the last frame laid them out.
fn whole(scroll: &ScrollHandle) -> Range<usize> {
    let view = scroll.bounds();
    let shift = scroll.offset().y;
    let inside = |index: usize| {
        scroll.bounds_for_item(index).is_some_and(|item| {
            item.top() + shift >= view.top() && item.bottom() + shift <= view.bottom()
        })
    };
    let count = scroll.children_count();
    match (0..count).find(|&index| inside(index)) {
        Some(start) => {
            start
                ..(start..count)
                    .find(|&index| !inside(index))
                    .unwrap_or(count)
        }
        None => 0..0,
    }
}

impl Workspace {
    /// Each session's mark and bell, else a terminal, in the list's order, the shown one selected, its name on hover; a click or Enter shows it.
    pub(super) fn strip(
        &mut self,
        now: Instant,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ids: Vec<EntityId> = self.sessions.iter().map(|session| session.id).collect();
        self.strip_focus.retain(|id, _| ids.contains(id));
        for id in &ids {
            self.strip_focus
                .entry(*id)
                .or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
        let focused = ids
            .iter()
            .position(|id| self.strip_focus[id].is_focused(window))
            .map(|index| (ids[index], index));
        let shown = ids.get(self.active).map(|id| (*id, self.active));
        let (seen, scroll) = (self.strip_seen.clone(), self.strip_scroll.clone());
        // Laid out before the list, so the list scrolls on this frame's height.
        let noting = canvas(
            move |bounds, _, _| {
                let now = Seen {
                    focused,
                    shown,
                    view: bounds.size.height,
                };
                if let Some(index) = wanted(&seen.get(), &now) {
                    log::debug!("app: the strip brings session {} into view", index + 1);
                    scroll.scroll_to_item(index);
                }
                seen.set(now);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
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
                .track_focus(&self.strip_focus[&id])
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
                .on_click(move |event, window, cx| {
                    workspace.update(cx, |this, cx| {
                        let ids: Vec<EntityId> = this.sessions.iter().map(|each| each.id).collect();
                        let Some(found) = shown_by(&ids, (index, id)) else {
                            return log::info!(
                                "app: the strip's session {id} is gone; the click does nothing"
                            );
                        };
                        // A key shows only a session whose item stands in view.
                        let keyed = matches!(event, ClickEvent::Keyboard(_));
                        let hidden = reveal(Some(found), ids.len(), whole(&this.strip_scroll));
                        if let Some(index) = hidden.filter(|_| keyed) {
                            this.strip_scroll.scroll_to_item(index);
                            cx.notify();
                            return log::info!(
                                "app: the strip's session {} scrolls into view first",
                                index + 1
                            );
                        }
                        this.select(found, window, cx)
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
        let list = div()
            .id("session-strip")
            .role(Role::List)
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.strip_scroll)
            .flex()
            .flex_col()
            .items_center()
            .gap_0p5()
            .p_1()
            .children(marks);
        div()
            .relative()
            .flex_none()
            .h_full()
            .child(noting)
            .child(list)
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
    fn an_item_out_of_view_is_scrolled_to_and_one_in_view_is_left() {
        assert_eq!(reveal(Some(7), 10, 0..5), Some(7), "below the view");
        assert_eq!(reveal(Some(1), 10, 3..8), Some(1), "above the view");
        assert_eq!(reveal(Some(4), 10, 3..8), None, "already whole");
        assert_eq!(reveal(Some(2), 10, 0..0), Some(2), "nothing laid out yet");
        assert_eq!(reveal(None, 10, 0..5), None);
        assert_eq!(reveal(Some(10), 10, 0..5), None, "past the last");
    }

    #[test]
    fn a_smaller_view_reveals_the_item_holding_the_keys() {
        let [a, b] = [1u64, 2].map(EntityId::from);
        let tall = Seen {
            focused: Some((b, 14)),
            shown: Some((a, 0)),
            view: gpui::px(760.),
        };
        let short = Seen {
            view: gpui::px(400.),
            ..tall
        };
        assert_eq!(
            wanted(&tall, &short),
            Some(14),
            "the view shrank under the keys"
        );
        assert_eq!(
            wanted(&tall, &tall),
            None,
            "nothing changed, a wheel scroll stays"
        );
        let headed = Seen {
            view: tall.view - gpui::px(32.),
            ..tall
        };
        assert_eq!(
            wanted(&tall, &headed),
            Some(14),
            "full screen left, the window's height held and the header took the strip's room"
        );
        let unfocused = Seen {
            focused: None,
            ..short
        };
        let resized = Seen {
            view: gpui::px(500.),
            ..unfocused
        };
        assert_eq!(
            wanted(&unfocused, &resized),
            Some(0),
            "without keys, the shown one"
        );
        let moved = Seen {
            focused: Some((b, 13)),
            ..tall
        };
        assert_eq!(wanted(&tall, &moved), Some(13), "a session above it left");
        assert_eq!(
            wanted(&Seen::default(), &unfocused),
            Some(0),
            "the strip appears"
        );
        let shown = Seen {
            shown: Some((b, 14)),
            focused: None,
            ..tall
        };
        assert_eq!(
            wanted(&unfocused, &shown),
            Some(14),
            "another session shown"
        );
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
