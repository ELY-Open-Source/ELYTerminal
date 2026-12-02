//! Settings › Terminal's snippets: each a name and a text its button types with Enter.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    feedback::InlineMessage,
    forms::{Input, InputEvent, TextInput},
    i18n::text,
    primitives::{IconName, Severity},
    settings::{SettingsRow, SettingsSection},
    theme::{ActiveTheme, ControlSize},
};
use gpui::{
    App, AppContext, Context, Entity, ParentElement, SharedString, Styled, Subscription, Window,
    div,
};

use super::super::{SettingsWindow, set};
use crate::settings::{SettingsStore, Snippet};

/// A snippet's fields, and why the last edit did not save.
pub struct Fields {
    name: Entity<TextInput>,
    text: Entity<TextInput>,
    refused: Option<SharedString>,
    _typed: [Subscription; 2],
}

/// Fields for each snippet the settings hold, each saving as it changes.
pub fn fields(window: &mut Window, cx: &mut Context<SettingsWindow>) -> Vec<Fields> {
    let snippets = SettingsStore::get(cx).snippets.clone();
    let mut input = |value: String, placeholder: &str, cx: &mut Context<SettingsWindow>| {
        let placeholder = text(cx, placeholder, &[]);
        cx.new(|cx| {
            let mut input = TextInput::new(window, cx).placeholder(placeholder);
            input.set_text(value, cx);
            input
        })
    };
    let mut made = Vec::new();
    for (at, snippet) in snippets.into_iter().enumerate() {
        let name = input(snippet.name, "et.snippet.name", cx);
        let text = input(snippet.text, "et.snippet.text", cx);
        let _typed = [&name, &text].map(|input| watch(input, at, cx));
        let refused = None;
        made.push(Fields {
            name,
            text,
            refused,
            _typed,
        });
    }
    made
}

/// Saves snippet `at` as its two fields show it when `input` changes, or keeps why not.
fn watch(input: &Entity<TextInput>, at: usize, cx: &mut Context<SettingsWindow>) -> Subscription {
    cx.subscribe(input, move |this, _, event: &InputEvent, cx| {
        if !matches!(event, InputEvent::Changed) {
            return;
        }
        let fields = &this.snippets[at];
        let read = |input: &Entity<TextInput>| input.read(cx).text().to_string();
        let snippet = Snippet {
            name: read(&fields.name),
            text: read(&fields.text),
        };
        let shown = format!("{snippet:?}");
        let saved = SettingsStore::update(cx, |settings| settings.snippets[at] = snippet);
        this.snippets[at].refused = match saved {
            Ok(()) => {
                log::info!("settings: snippet {at} is {shown}");
                None
            }
            Err(error) => {
                log::debug!("settings: snippet {at} stays: {error:#}");
                Some(format!("{error:#}").into())
            }
        };
        cx.notify();
    })
}

impl SettingsWindow {
    /// Each snippet's fields and Remove, then Add snippet.
    pub(super) fn snippets_section(&self, cx: &Context<Self>) -> SettingsSection {
        let this = cx.entity();
        let word = |key: &str| text(cx, key, &[]);
        let snippets = &SettingsStore::get(cx).snippets;
        let mut section =
            SettingsSection::new(word("et.snippets")).description(word("et.snippets_hint"));
        for (at, (snippet, fields)) in snippets.iter().zip(&self.snippets).enumerate() {
            let remove = Button::new(("snippet-remove", at), word("et.appearance.remove"))
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
                .on_click({
                    let this = this.clone();
                    move |_, window, cx| remove(&this, at, window, cx)
                });
            let refused = fields.refused.clone();
            let control = div()
                .w(cx.theme().prose_width())
                .flex()
                .flex_col()
                .gap_1()
                .child(Input::new(&fields.name))
                .child(Input::new(&fields.text))
                .children(refused.map(|why| InlineMessage::new(Severity::Danger, why)))
                .child(div().flex().child(remove));
            section = section.row(SettingsRow::new(snippet.name.clone()).control(control));
        }
        let add = Button::new("snippet-add", word("et.snippet.add"))
            .icon(IconName::Plus)
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            .on_click(move |_, window, cx| add(&this, window, cx));
        section.row(div().flex().child(add))
    }
}

/// An empty snippet, named after the first number free.
fn add(this: &Entity<SettingsWindow>, window: &mut Window, cx: &mut App) {
    let snippets = &SettingsStore::get(cx).snippets;
    let name = (1..)
        .map(|n| text(cx, "et.snippet.new", &[("number", &n.to_string())]).to_string())
        .find(|name| snippets.iter().all(|snippet| &snippet.name != name))
        .expect("a free number");
    let snippet = Snippet {
        name,
        text: String::new(),
    };
    let change = format!("snippet {:?} added", snippet.name);
    if set(this, change, cx, |settings| settings.snippets.push(snippet)) {
        this.update(cx, |this, cx| this.snippets = fields(window, cx));
    }
}

/// Snippet `at` gone, the fields made again for those left.
fn remove(this: &Entity<SettingsWindow>, at: usize, window: &mut Window, cx: &mut App) {
    let change = format!("snippet {at} removed");
    if set(this, change, cx, |settings| {
        settings.snippets.remove(at);
    }) {
        this.update(cx, |this, cx| this.snippets = fields(window, cx));
    }
}
