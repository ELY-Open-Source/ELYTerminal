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
    snippets
        .into_iter()
        .map(|snippet| made(snippet, window, cx))
        .collect()
}

/// One snippet's fields; its text field takes lines, so a pasted newline is refused, not flattened.
fn made(snippet: Snippet, window: &mut Window, cx: &mut Context<SettingsWindow>) -> Fields {
    let name = cx.new(|cx| {
        let mut input = TextInput::new(window, cx).placeholder_key("et.snippet.name");
        input.set_text(snippet.name, cx);
        input
    });
    let text = cx.new(|cx| {
        let mut input = TextInput::new(window, cx)
            .multi_line(1, 4)
            .placeholder_key("et.snippet.text");
        input.set_text(snippet.text, cx);
        input
    });
    let _typed = [&name, &text].map(|input| watch(input, cx));
    Fields {
        name,
        text,
        refused: None,
        _typed,
    }
}

/// Saves the snippet `input` belongs to as its two fields show it, or keeps why not.
fn watch(input: &Entity<TextInput>, cx: &mut Context<SettingsWindow>) -> Subscription {
    cx.subscribe(input, move |this, input, event: &InputEvent, cx| {
        if !matches!(event, InputEvent::Changed) {
            return;
        }
        let at = this
            .snippets
            .iter()
            .position(|fields| fields.name == input || fields.text == input)
            .expect("a snippet's field belongs to a snippet");
        let fields = &this.snippets[at];
        let read = |input: &Entity<TextInput>| input.read(cx).text().to_string();
        let snippet = Snippet {
            name: read(&fields.name),
            text: read(&fields.text),
        };
        let (name, bytes) = (snippet.name.clone(), snippet.text.len());
        let saved = SettingsStore::update(cx, |settings| settings.snippets[at] = snippet);
        this.snippets[at].refused = match saved {
            Ok(()) => {
                log::info!("settings: snippet {at} is {name:?}, {bytes} bytes of text");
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
                    move |_, _, cx| remove(&this, at, cx)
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
    if set(this, change, cx, |settings| {
        settings.snippets.push(snippet.clone())
    }) {
        this.update(cx, |this, cx| this.snippets.push(made(snippet, window, cx)));
    }
}

/// Snippet `at` gone with its fields, the others' drafts kept.
fn remove(this: &Entity<SettingsWindow>, at: usize, cx: &mut App) {
    let change = format!("snippet {at} removed");
    if set(this, change, cx, |settings| {
        settings.snippets.remove(at);
    }) {
        this.update(cx, |this, _| this.snippets.remove(at));
    }
}
