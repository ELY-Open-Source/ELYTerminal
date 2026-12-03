//! Every command a key runs: its name in the settings, its words, its keys, and the keymap built from them.

use std::collections::BTreeMap;

use anyhow::{Context as _, bail, ensure};
use ely_gpui_component::forms::{Copy, Paste, SelectAll};
use ely_gpui_component::i18n::text;
use gpui::{
    Action, App, Global, KeyBinding, KeyBindingContextPredicate, Keystroke, Modifiers, NoAction,
    SharedString,
};

use crate::{
    menus::{self, Bigger, Minimize, OS, Quit, ResetSize, Smaller, ToggleFullScreen},
    sessions::Toward,
    settings::{
        SettingsStore,
        window::{self, CloseSettings, OpenSettings},
    },
    term::input::{self, Clear, Find, FindNewer, NextPrompt, PreviousPrompt},
    workspace::{
        self, CloseSession, LastSession, MovePane, NewSession, NextPane, NextSession, PreviousPane,
        PreviousSession, SelectSession, SplitDown, SplitRight, TogglePanel, ToggleSessions,
    },
};

/// The sessions a key shows by their place.
pub const PLACES: usize = 8;

/// What gpui names a modifier pressed alone.
pub const MODIFIERS: [&str; 5] = ["shift", "control", "alt", "platform", "function"];

/// Ely's focus keys, which the terminal hands its program: bound deeper than any command, so none takes them.
const FOCUS_KEYS: [&str; 4] = ["tab", "shift-tab", "f6", "shift-f6"];

/// Where a key that types runs: outside Ely's text fields, the palettes' among them.
const OUTSIDE_FIELDS: &str = "!ElyInput";

/// The keys the user chose, by command; a command it leaves out keeps its own.
pub type Shortcuts = BTreeMap<String, Vec<String>>;

/// A command, with the keys it has until the settings name others.
pub struct Command {
    /// Its name in the settings.
    pub name: String,
    /// Its group's words and its own.
    pub group: &'static str,
    pub label: &'static str,
    /// The session's number its words name.
    pub number: Option<usize>,
    context: Option<&'static str>,
    own: Vec<&'static str>,
    action: Box<dyn Action>,
}

impl Command {
    /// The context its keys run in, none for every window.
    pub fn context(&self) -> Option<&'static str> {
        self.context
    }

    /// Whether a button may run it: the find box's and Settings' own run only where their keys' focus is.
    pub fn pinnable(&self) -> bool {
        self.context
            .is_none_or(|context| context != input::FIND_INPUT && context != window::CONTEXT)
    }

    /// The context `key` binds in: its own, and outside text fields for a key that types, but the find box's own.
    fn binds(&self, key: &str) -> Option<String> {
        let own = self.context.map(str::to_string);
        if !types(key) || self.context == Some(input::FIND_INPUT) {
            return own;
        }
        Some(own.map_or(OUTSIDE_FIELDS.to_string(), |own| {
            format!("{own} && {OUTSIDE_FIELDS}")
        }))
    }

    /// What it runs.
    pub fn action(&self) -> Box<dyn Action> {
        self.action.boxed_clone()
    }

    /// Its words, a session's number among them.
    pub fn title(&self, cx: &App) -> SharedString {
        let number = self.number.map(|number| number.to_string());
        match &number {
            Some(number) => text(cx, self.label, &[("number", number)]),
            None => text(cx, self.label, &[]),
        }
    }

    /// Its keys: the settings', else its own.
    pub fn keys(&self, shortcuts: &Shortcuts, commands: &[Command]) -> Vec<String> {
        match shortcuts.get(&self.name) {
            Some(keys) => keys.clone(),
            None => self
                .own
                .iter()
                .filter(|key| self.taker(key, shortcuts, commands).is_none())
                .map(|key| key.to_string())
                .collect(),
        }
    }

    /// The command the user gave `key` to, which this one's own key yields to.
    fn taker<'a>(
        &self,
        key: &str,
        shortcuts: &Shortcuts,
        commands: &'a [Command],
    ) -> Option<&'a Command> {
        let stroke = |key: &str| Some(Keystroke::parse_with_os(key, OS).ok()?.unparse(OS));
        let own = stroke(key)?;
        commands.iter().find(|other| {
            other.name != self.name
                && self.meets(other)
                && shortcuts.get(&other.name).is_some_and(|keys| {
                    keys.iter()
                        .any(|chosen| stroke(chosen).as_ref() == Some(&own))
                })
        })
    }

    /// Whether a key of both would run one of them only: they share a window.
    fn meets(&self, other: &Self) -> bool {
        let settings = |command: &Self| command.context == Some(window::CONTEXT);
        self.context.is_none() || other.context.is_none() || settings(self) == settings(other)
    }
}

/// Whether `key` types into a text field: a character, alone or with Shift.
fn types(key: &str) -> bool {
    Keystroke::parse_with_os(key, OS).is_ok_and(|stroke| {
        let held = stroke.modifiers;
        let typed = stroke.key == "space" || stroke.key.chars().count() == 1;
        typed && !(held.control || held.alt || held.platform || held.function)
    })
}

/// Refuses a command no table names, a key that does not read, and a key two commands of one window hold.
pub fn check(shortcuts: &Shortcuts) -> anyhow::Result<()> {
    let commands = commands();
    for name in shortcuts.keys() {
        ensure!(
            commands.iter().any(|command| command.name == *name),
            "shortcuts names {name}, which is no command"
        );
    }
    let mut held: Vec<(String, &Command)> = Vec::new();
    for command in &commands {
        for key in command.keys(shortcuts, &commands) {
            let stroke = Keystroke::parse_with_os(&key, OS)
                .with_context(|| format!("shortcuts: {}'s {key:?} is no key", command.name))?;
            // gpui reads any word as a key's name.
            let named = !stroke.key.is_empty()
                && !stroke.key.contains(char::is_whitespace)
                && !MODIFIERS.contains(&stroke.key.as_str());
            ensure!(named, "shortcuts: {}'s {key:?} names no key", command.name);
            let stroke = stroke.unparse(OS);
            ensure!(
                !FOCUS_KEYS.contains(&stroke.as_str()),
                "shortcuts: {key} moves the focus and goes to the terminal's program, so {} cannot take it",
                command.name
            );
            let taken = held
                .iter()
                .find(|(other, holder)| *other == stroke && holder.meets(command));
            if let Some((_, holder)) = taken {
                bail!(
                    "shortcuts: {key} runs {} already, so {} cannot take it",
                    holder.name,
                    command.name
                );
            }
            held.push((stroke, command));
        }
    }
    Ok(())
}

/// Refuses a pinned name no table names, one no button may run, and one pinned twice.
pub fn check_pinned(pinned: &[String]) -> anyhow::Result<()> {
    let commands = commands();
    for (at, name) in pinned.iter().enumerate() {
        let command = commands
            .iter()
            .find(|command| command.name == *name)
            .with_context(|| format!("pinned names {name}, which is no command"))?;
        ensure!(
            command.pinnable(),
            "pinned names {name}, which runs only where its keys' focus is"
        );
        ensure!(!pinned[..at].contains(name), "pinned names {name} twice");
    }
    Ok(())
}

/// The bindings Ely made before ELYTerminal's own.
struct Base(Vec<KeyBinding>);

impl Global for Base {}

/// The modifiers of the last key pressed, read before bindings run, since an action carries no key.
#[derive(Clone, Copy, Default)]
pub struct Pressed(pub Modifiers);

impl Global for Pressed {}

/// Keeps Ely's bindings, then binds every command as the settings say.
pub fn init(cx: &mut App) {
    let base = cx.key_bindings().borrow().bindings().cloned().collect();
    cx.set_global(Base(base));
    cx.set_global(Pressed::default());
    cx.intercept_keystrokes(|event, _, cx| cx.set_global(Pressed(event.keystroke.modifiers)))
        .detach();
    apply(cx);
    let mut bound = SettingsStore::get(cx).shortcuts.clone();
    cx.observe_global::<SettingsStore>(move |cx| {
        let now = &SettingsStore::get(cx).shortcuts;
        if *now != bound {
            bound = now.clone();
            apply(cx);
        }
    })
    .detach();
}

/// Builds the keymap again from Ely's bindings and the settings, and the menu bar with it.
pub fn apply(cx: &mut App) {
    let shortcuts = SettingsStore::get(cx).shortcuts.clone();
    let mut bindings = cx.global::<Base>().0.clone();
    // Ely's focus keys reach the terminal's listeners.
    bindings.extend(FOCUS_KEYS.map(|key| KeyBinding::new(key, NoAction, Some(input::CONTEXT))));
    let commands = commands();
    for command in &commands {
        for key in &command.own {
            if let Some(taker) = command.taker(key, &shortcuts, &commands) {
                log::info!(
                    "keymap: {}'s own {key} yields to {}, which the settings give it",
                    command.name,
                    taker.name
                );
            }
        }
        for key in command.keys(&shortcuts, &commands) {
            let binds = command.binds(&key);
            let context = binds.as_deref().map(|context| {
                KeyBindingContextPredicate::parse(context)
                    .expect("a command's context parses")
                    .into()
            });
            if binds.as_deref() != command.context {
                log::info!(
                    "keymap: {}'s {key} types, so it runs outside text fields",
                    command.name
                );
            }
            let action = command.action.boxed_clone();
            let binding = KeyBinding::load(&key, action, context, false, None, cx)
                .expect("the settings checked the key");
            bindings.push(binding);
        }
    }
    let count = bindings.len();
    cx.clear_key_bindings();
    cx.bind_keys(bindings);
    cx.set_menus(menus::menus(cx));
    log::info!(
        "keys: {count} bindings, {} commands the settings rebind",
        shortcuts.len()
    );
}

mod table;
#[cfg(test)]
mod tests;

pub use table::commands;
