//! Theme cards, each a small window in its theme's colors.

use ely_gpui_component::{
    buttons::IconButton,
    forms::RadioCard,
    i18n::text,
    layout::SimpleGrid,
    primitives::IconName,
    theme::{ActiveTheme, ControlSize, Mix, Radius, TextSize},
};
use gpui::{
    App, Div, Entity, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, Styled, Window, div, relative, rems,
};

use super::super::{SettingsWindow, set};
use crate::{
    settings::Settings,
    themes::{self, TerminalTheme},
};

/// Omarchy's theme where followed, then every built-in, as cards; `dark` picks the dark system's.
pub(super) fn grid(
    this: &Entity<SettingsWindow>,
    title: Option<SharedString>,
    dark: bool,
    settings: &Settings,
    window: &Window,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let (field, chosen) = if dark {
        ("dark_theme", settings.dark_theme.as_deref())
    } else {
        ("theme", Some(settings.theme.as_str()))
    };
    let omarchy = cx
        .try_global::<themes::Omarchy>()
        .map(|omarchy| omarchy.0.clone());
    let custom = settings.custom_themes.iter().map(|theme| {
        theme
            .theme()
            .unwrap_or_else(|error| panic!("validation admits it: {error:#}"))
    });
    let shown: Vec<TerminalTheme> = omarchy
        .into_iter()
        .chain(themes::all().iter().cloned())
        .chain(custom)
        .collect();
    let cards = shown.iter().map(|each| {
        let (id, asked) = (each.id.clone(), this.clone());
        let key = SharedString::from(format!("{field}-{id}"));
        let own = settings.custom_themes.iter().any(|theme| theme.id == *id);
        let bin = own.then(|| bin(&asked, field, &id, &each.name, cx));
        let this = this.clone();
        let card = RadioCard::new(key, chosen == Some(id.as_ref()), each.name.clone())
            .preview(preview(each, cx))
            .on_select(move |_, cx| {
                set(&this, format!("{field} is {id}"), cx, |settings| {
                    if dark {
                        settings.dark_theme = Some(id.to_string());
                    } else {
                        settings.theme = id.to_string();
                    }
                });
            });
        // One cell, so the card keeps its row's height; its bin comes next in Tab order.
        div()
            .relative()
            .grid()
            .child(card)
            .children(bin)
            .into_any_element()
    });
    let add = (!dark).then(|| super::custom::add_card(this, cx).into_any_element());
    let rem = window.rem_size();
    let (min, gap) = (
        theme.label_width().to_pixels(rem),
        rems(0.75).to_pixels(rem),
    );
    div()
        .flex()
        .flex_col()
        .gap_2()
        .py_3()
        .border_b_1()
        .border_color(theme.colors.border)
        .children(title.map(|title| div().text_size(theme.text_size(TextSize::Sm)).child(title)))
        .child(
            SimpleGrid::new(SharedString::from(format!("{field}-grid")), min, gap)
                .children(cards)
                .children(add),
        )
}

/// Asks to delete custom theme `id`, in its card's lower corner, clear of the name; the press never reaches the card.
fn bin(this: &Entity<SettingsWindow>, field: &str, id: &str, name: &str, cx: &App) -> Div {
    let theme = cx.theme();
    let key = SharedString::from(format!("bin-{field}-{id}"));
    let (this, id) = (this.clone(), id.to_string());
    #[cfg(test)]
    let selector = key.to_string();
    let corner = div()
        .absolute()
        .bottom_5()
        .right_5()
        .rounded(theme.radius(Radius::Md))
        .bg(theme.colors.surface)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            IconButton::new(key, IconName::Trash2)
                .size(ControlSize::Sm)
                .tooltip(text(cx, "et.custom.delete_named", &[("name", name)]))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    this.update(cx, |this, cx| this.ask_delete(id.clone(), cx));
                }),
        );
    #[cfg(test)]
    let corner = corner.debug_selector(|| selector);
    corner
}

/// A small window in `theme`'s colors: the sessions strip, then a prompt, its output and the cursor.
fn preview(theme: &TerminalTheme, cx: &App) -> Div {
    let (bg, fg) = (theme.background, theme.foreground);
    let bar = |color: Hsla, width: f32| div().h_1().w(relative(width)).rounded_full().bg(color);
    let prompt = |end: Div| {
        let dot = div()
            .flex_none()
            .size_1p5()
            .rounded_full()
            .bg(theme.ansi[2]);
        div().flex().items_center().gap_1().child(dot).child(end)
    };
    let strip = div()
        .w(relative(0.2))
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .pt_2()
        .bg(bg.mix(&fg, 0.06))
        .children([0.6, 0.3, 0.3].map(|alpha| bar(fg.opacity(alpha), 0.6)));
    let lines = div()
        .flex_1()
        .flex()
        .flex_col()
        .justify_center()
        .gap_1()
        .px_2()
        .child(prompt(bar(fg, 0.5)))
        .child(bar(theme.ansi[4], 0.75))
        .child(bar(theme.ansi[5], 0.55))
        .child(prompt(div().flex_none().w_1p5().h_2p5().bg(theme.cursor)));
    let chrome = cx.theme();
    div()
        .w_full()
        .aspect_ratio(2.)
        .flex()
        .overflow_hidden()
        .rounded(chrome.radius(Radius::Sm))
        .border_1()
        .border_color(chrome.colors.border)
        .bg(bg)
        .child(strip)
        .child(lines)
}
