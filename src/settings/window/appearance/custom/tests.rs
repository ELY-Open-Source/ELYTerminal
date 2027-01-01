//! A custom theme's bin, pressed in a window.

use std::{fs, path::PathBuf};

use ely_gpui_component::theme::Platform;
use gpui::{Entity, KeyUpEvent, Keystroke, Modifiers, TestAppContext, VisualTestContext};

use super::*;
use crate::{settings::Settings, updates::Updates};

/// What the settings file holds before a test changes it.
const KEPT: &str = "as it was";

/// A settings file of one test's own, gone with it.
struct File(PathBuf);

impl File {
    fn new(name: &str) -> Self {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("bin-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("the test's folder is made");
        let file = folder.join("settings.json");
        fs::write(&file, KEPT).expect("the file is written");
        Self(file)
    }

    fn read(&self) -> String {
        fs::read_to_string(&self.0).expect("the file reads")
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let folder = self.0.parent().expect("the file has a folder");
        fs::remove_dir_all(folder).expect("the test's folder goes");
    }
}

/// The settings window at Appearance, two custom themes saved, `worn` and `dark` chosen.
fn opened<'a>(
    worn: &str,
    dark: Option<&str>,
    file: &File,
    cx: &'a mut TestAppContext,
) -> (Entity<SettingsWindow>, &'a mut VisualTestContext) {
    let one = CustomTheme::from_ely_dark(&[], "One".into());
    let two = CustomTheme::from_ely_dark(std::slice::from_ref(&one), "Two".into());
    assert_eq!((one.id.as_str(), two.id.as_str()), ("custom-1", "custom-2"));
    let settings = Settings {
        theme: worn.into(),
        dark_theme: dark.map(Into::into),
        custom_themes: vec![one, two],
        ..Settings::default()
    };
    cx.update(|cx| {
        ely_gpui_component::init_for_tests(cx);
        cx.set_global(SettingsStore::new(settings, file.0.clone()));
        cx.set_global(Updates::Unchecked);
        crate::i18n::init(cx);
    });
    let (this, cx) = cx.add_window_view(SettingsWindow::new);
    this.update(cx, |this, cx| {
        this.section = "appearance".into();
        cx.notify();
    });
    // Tall enough that no card is scrolled out of reach.
    cx.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(4000.)));
    settle(cx);
    (this, cx)
}

fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

/// A key down and up, as a button takes it.
fn key(key: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(key);
    settle(cx);
    let os = ely_gpui_component::typography::keys::os(Platform::current());
    let keystroke = Keystroke::parse_with_os(key, os).expect("a key");
    cx.simulate_event(KeyUpEvent { keystroke });
    settle(cx);
}

fn names(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        let themes = &SettingsStore::get(cx).custom_themes;
        themes.iter().map(|theme| theme.name.clone()).collect()
    })
}

fn chosen(cx: &mut VisualTestContext) -> (String, Option<String>) {
    cx.update(|_, cx| {
        let settings = SettingsStore::get(cx);
        (settings.theme.clone(), settings.dark_theme.clone())
    })
}

fn asking(this: &Entity<SettingsWindow>, cx: &mut VisualTestContext) -> bool {
    this.read_with(cx, |this, _| this.deleting.is_some())
}

/// Presses `bin`; the question opens with Cancel focused.
fn press(this: &Entity<SettingsWindow>, bin: &'static str, cx: &mut VisualTestContext) {
    let at = cx.debug_bounds(bin).expect("the card has a bin").center();
    cx.simulate_click(at, Modifiers::default());
    settle(cx);
    assert!(asking(this, cx), "the bin asks");
    cx.update(|window, cx| window.simulate_next_frame(cx));
    settle(cx);
}

/// The red button, one Tab after Cancel.
fn confirm(this: &Entity<SettingsWindow>, cx: &mut VisualTestContext) {
    key("tab", cx);
    key("enter", cx);
    assert!(!asking(this, cx), "the question closes");
}

#[gpui::test]
fn a_theme_not_worn_goes_from_its_card_and_the_worn_one_stays(cx: &mut TestAppContext) {
    let file = File::new("unworn");
    let (this, cx) = opened("custom-1", None, &file, cx);
    press(&this, "bin-theme-custom-2", cx);
    assert_eq!(chosen(cx).0, "custom-1", "the bin chooses nothing");
    assert_eq!(names(cx), ["One", "Two"], "nothing goes before the answer");
    confirm(&this, cx);
    assert_eq!(names(cx), ["One"]);
    assert_eq!(chosen(cx).0, "custom-1");
    let saved: Settings = serde_json::from_str(&file.read()).expect("the saved settings read");
    assert_eq!(saved.theme, "custom-1");
    assert_eq!(saved.custom_themes.len(), 1);
    assert_eq!(saved.custom_themes[0].id, "custom-1");
}

#[gpui::test]
fn a_theme_chosen_for_the_dark_side_alone_goes_and_ely_dark_takes_it(cx: &mut TestAppContext) {
    let file = File::new("dark");
    let (this, cx) = opened("ely-light", Some("custom-2"), &file, cx);
    press(&this, "bin-dark_theme-custom-2", cx);
    confirm(&this, cx);
    assert_eq!(names(cx), ["One"]);
    assert_eq!(chosen(cx), ("ely-light".into(), Some("ely-dark".into())));
}

#[gpui::test]
fn cancel_and_escape_keep_the_theme_and_the_file(cx: &mut TestAppContext) {
    let file = File::new("cancel");
    let (this, cx) = opened("custom-1", None, &file, cx);
    for answer in ["enter", "escape"] {
        press(&this, "bin-theme-custom-2", cx);
        key(answer, cx);
        assert!(!asking(&this, cx), "{answer} closes the question");
        assert_eq!(names(cx), ["One", "Two"], "{answer}");
        assert_eq!(chosen(cx).0, "custom-1", "{answer}");
        assert_eq!(file.read(), KEPT, "{answer} leaves the file");
    }
}

#[gpui::test]
fn the_question_goes_with_a_theme_gone_elsewhere(cx: &mut TestAppContext) {
    let file = File::new("gone");
    let (this, cx) = opened("custom-1", None, &file, cx);
    press(&this, "bin-theme-custom-2", cx);
    cx.update(|_, cx| SettingsStore::update(cx, |settings| forget(settings, "custom-2")))
        .expect("the settings save");
    settle(cx);
    assert!(!asking(&this, cx));
}

#[gpui::test]
fn no_built_in_card_has_a_bin(cx: &mut TestAppContext) {
    let file = File::new("built-in");
    let (_, cx) = opened("ely-dark", None, &file, cx);
    assert!(cx.debug_bounds("bin-theme-custom-1").is_some());
    assert!(cx.debug_bounds("bin-theme-ely-dark").is_none());
    assert!(cx.debug_bounds("bin-theme-ely-light").is_none());
}
