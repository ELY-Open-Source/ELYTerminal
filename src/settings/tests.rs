use std::env;

use gpui::DummyKeyboardMapper;

use super::*;

/// Keys as written, which no keyboard folds.
const KEYS: crate::menus::Mapper<'static> = &DummyKeyboardMapper;

#[test]
fn defaults_are_valid() {
    Settings::default().validate(KEYS).expect("defaults pass");
}

#[test]
fn a_file_without_the_session_switches_leaves_them_on() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert!(settings.drag_sessions, "a drag reorders a row by default");
    assert!(
        settings.session_menu,
        "a right press opens the menu by default"
    );
}

#[test]
fn a_file_without_files_menu_leaves_it_off() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert!(
        !settings.files_menu,
        "a right press on Files opens nothing by default"
    );
}

#[test]
fn natural_text_editing_is_on_by_default_on_macos_and_a_saved_false_stays() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert_eq!(settings.natural_text_editing, cfg!(target_os = "macos"));
    let settings: Settings =
        serde_json::from_str(r#"{"natural_text_editing": false}"#).expect("a saved switch reads");
    assert!(!settings.natural_text_editing);
}

#[test]
fn a_backdrop_is_acrylic_unless_named() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert_eq!(settings.backdrop, Backdrop::Acrylic);
    let settings: Settings =
        serde_json::from_str(r#"{"backdrop": "mica_alt"}"#).expect("Mica Alt is a backdrop");
    assert_eq!(settings.backdrop, Backdrop::MicaAlt);
    assert!(serde_json::from_str::<Settings>(r#"{"backdrop": "glass"}"#).is_err());
}

#[test]
fn antialias_is_grayscale_unless_subpixel_is_named() {
    assert_eq!(Settings::default().text_antialias, Antialias::Grayscale);
    let settings: Settings = serde_json::from_str(r#"{"text_antialias": "subpixel"}"#)
        .expect("subpixel is an antialiasing");
    assert_eq!(settings.text_antialias, Antialias::Subpixel);
    assert!(serde_json::from_str::<Settings>(r#"{"text_antialias": "cleartype"}"#).is_err());
}

#[test]
fn a_value_out_of_range_names_its_field() {
    let settings = Settings {
        line_height: 2.5,
        ..Settings::default()
    };
    let error = settings.validate(KEYS).expect_err("2.5 is too tall");
    assert_eq!(error.to_string(), "line_height is 2.5, outside 1 to 2");
    let settings = Settings {
        font_weight: 950.0,
        ..Settings::default()
    };
    let error = settings.validate(KEYS).expect_err("950 is past black");
    assert_eq!(error.to_string(), "font_weight is 950, outside 100 to 900");
    let settings = Settings {
        scrollback: 100_001,
        ..Settings::default()
    };
    let error = settings.validate(KEYS).expect_err("too many lines");
    assert_eq!(
        error.to_string(),
        "scrollback is 100001, outside 0 to 100000"
    );
    let settings = Settings {
        window_width: 50.0,
        ..Settings::default()
    };
    let error = settings.validate(KEYS).expect_err("too narrow");
    assert_eq!(
        error.to_string(),
        "window_width is 50, outside 100 to 16384"
    );
    let settings = Settings {
        panel_width: 1000.0,
        ..Settings::default()
    };
    let error = settings.validate(KEYS).expect_err("too wide");
    assert_eq!(error.to_string(), "panel_width is 1000, outside 160 to 960");
}

#[test]
fn fallback_fonts_are_none_unless_named_and_none_is_empty() {
    let older: Settings = serde_json::from_str(r#"{"font_family":"Menlo"}"#).expect("parses");
    assert!(older.font_fallbacks.is_empty(), "a file from before");
    let named: Settings =
        serde_json::from_str(r#"{"font_fallbacks":["Kaiti SC","Noto Sans CJK SC"]}"#)
            .expect("parses");
    assert_eq!(named.font_fallbacks, ["Kaiti SC", "Noto Sans CJK SC"]);
    named.validate(KEYS).expect("named families pass");
    let empty = Settings {
        font_fallbacks: vec!["Kaiti SC".into(), String::new()],
        ..Settings::default()
    };
    let error = empty.validate(KEYS).expect_err("an empty family");
    assert_eq!(error.to_string(), "font_fallbacks holds an empty family");
}

#[test]
fn a_nan_is_out_of_range() {
    let settings = Settings {
        font_size: f32::NAN,
        ..Settings::default()
    };
    assert!(settings.validate(KEYS).is_err());
}

#[test]
fn an_unknown_theme_fails() {
    let settings = Settings {
        dark_theme: Some(String::new()),
        ..Settings::default()
    };
    assert_eq!(
        settings.validate(KEYS).expect_err("empty").to_string(),
        "dark_theme is \"\", no built-in or custom theme"
    );
    let settings = Settings {
        theme: "mocha".into(),
        ..Settings::default()
    };
    assert_eq!(
        settings.validate(KEYS).expect_err("unknown").to_string(),
        "theme is \"mocha\", no built-in or custom theme"
    );
}

#[test]
fn start_in_a_folder_needs_one_that_exists_at_a_full_path() {
    let mut settings: Settings =
        serde_json::from_str(r#"{"start_in": "folder"}"#).expect("a known choice");
    assert!(settings.validate(KEYS).is_err(), "Folder with none named");
    let gone = env::temp_dir().join(format!("elyterminal-gone-{}", std::process::id()));
    for folder in ["relative/folder".into(), gone.display().to_string()] {
        settings.start_folder = folder;
        assert!(
            settings.validate(KEYS).is_err(),
            "{:?}",
            settings.start_folder
        );
    }
    settings.start_folder = env::temp_dir().display().to_string();
    settings.validate(KEYS).expect("a folder that exists");
    settings.start_in = StartIn::Home;
    settings.start_folder = gone.display().to_string();
    assert!(
        settings.validate(KEYS).is_err(),
        "a folder kept for later is checked too"
    );
    settings.start_folder.clear();
    settings.validate(KEYS).expect("home, no folder");
}

#[test]
fn a_window_place_is_kept_within_its_range() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert_eq!(settings.window_place, None, "a first start centers");
    let place = |display: &str, x, y| Settings {
        window_place: Some(super::Place {
            display: display.into(),
            x,
            y,
        }),
        ..Settings::default()
    };
    let error = place("d", -100.0, 40000.0)
        .validate(KEYS)
        .expect_err("past every screen");
    assert_eq!(
        error.to_string(),
        "window_place is 40000, outside -32768 to 32768"
    );
    let error = place("", 0.0, 0.0).validate(KEYS).expect_err("no display");
    assert_eq!(error.to_string(), "window_place names no display");
    place("d", -2560.0, -200.0)
        .validate(KEYS)
        .expect("a place within range");
}

#[test]
fn a_custom_theme_is_chosen_by_its_id_and_held_once() {
    let mine = crate::themes::CustomTheme::from_ely_dark(&[], "Mine".into());
    let settings = Settings {
        theme: mine.id.clone(),
        custom_themes: vec![mine.clone()],
        ..Settings::default()
    };
    settings.validate(KEYS).expect("a custom theme by its id");
    let gone = Settings {
        custom_themes: Vec::new(),
        ..settings.clone()
    };
    assert_eq!(
        gone.validate(KEYS).expect_err("no such theme").to_string(),
        "theme is \"custom-1\", no built-in or custom theme"
    );
    let twice = Settings {
        custom_themes: vec![mine.clone(), mine],
        ..settings
    };
    assert_eq!(
        twice.validate(KEYS).expect_err("one id twice").to_string(),
        "custom_themes holds custom-1 twice"
    );
}

#[test]
fn a_background_image_is_a_file_at_a_full_path() {
    let image = |path: &str| Settings {
        background_image: path.into(),
        ..Settings::default()
    };
    assert_eq!(
        image("a.png")
            .validate(KEYS)
            .expect_err("relative")
            .to_string(),
        "background_image is \"a.png\", not a full path"
    );
    let dir = std::env::temp_dir();
    let missing = dir.join("elyterminal-no-such-image.png");
    let missing = missing.to_str().expect("utf-8");
    assert!(image(missing).validate(KEYS).is_err(), "no file there");
    let folder = dir.to_str().expect("utf-8");
    assert!(
        image(folder).validate(KEYS).is_err(),
        "a folder is no picture"
    );
    let file = dir.join("elyterminal-background.png");
    std::fs::write(&file, b"\x89PNG").expect("a file");
    image(file.to_str().expect("utf-8"))
        .validate(KEYS)
        .expect("a file at a full path");
}

#[test]
fn the_interface_wears_the_system_font_at_13_px_unless_named() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert_eq!(
        (settings.interface_font.as_str(), settings.interface_size),
        ("", 13)
    );
    let named: Settings =
        serde_json::from_str(r#"{"interface_font":"Menlo","interface_size":16}"#).expect("parses");
    assert_eq!(
        (named.interface_font.as_str(), named.interface_size),
        ("Menlo", 16)
    );
    named.validate(KEYS).expect("16 px passes");
    for size in [11, 17] {
        let settings = Settings {
            interface_size: size,
            ..Settings::default()
        };
        let error = settings.validate(KEYS).expect_err("outside 12 to 16");
        assert_eq!(
            error.to_string(),
            format!("interface_size is {size}, outside 12 to 16")
        );
    }
}

#[test]
fn a_picture_lies_under_the_terminal_unless_the_window_is_chosen() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert_eq!(settings.background_scope, BackgroundScope::Terminal);
    let window: Settings =
        serde_json::from_str(r#"{"background_scope":"window"}"#).expect("a scope");
    assert_eq!(window.background_scope, BackgroundScope::Window);
    let json = serde_json::to_string(&window).expect("the settings write");
    assert!(json.contains(r#""background_scope":"window""#), "{json}");
}

#[test]
fn a_picture_covers_its_box_unless_the_settings_say_more() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert_eq!(settings.background_size, PictureSize::Cover);
    assert_eq!(settings.background_position, PicturePosition::default());
    assert_eq!(settings.background_repeat, PictureRepeat::NoRepeat);
    let sized: Settings = serde_json::from_str(
        r#"{"background_size":"51% auto","background_position":"125% 100%","background_repeat":"repeat_x"}"#,
    )
    .expect("a size, a position and a repeat");
    assert_eq!(sized.background_size.to_string(), "51% auto");
    assert_eq!(sized.background_position.to_string(), "125% 100%");
    assert_eq!(sized.background_repeat, PictureRepeat::RepeatX);
    let json = serde_json::to_string(&sized).expect("the settings write");
    assert!(json.contains(r#""background_size":"51% auto""#), "{json}");
    assert!(
        json.contains(r#""background_position":"125% 100%""#),
        "{json}"
    );
    assert!(json.contains(r#""background_repeat":"repeat_x""#), "{json}");
}

#[test]
fn a_gradient_keeps_its_angle_and_colors() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert!(!settings.background_gradient);
    assert_eq!(settings.background_gradient_angle, 180.0);
    assert_eq!(settings.background_gradient_from, "#00000000");
    assert_eq!(settings.background_gradient_to, "#00000000");
    let painted: Settings = serde_json::from_str(
        r##"{"background_gradient":true,"background_gradient_angle":45,"background_gradient_from":"#202030cc","background_gradient_to":"#00000000"}"##,
    )
    .expect("a gradient");
    assert!(painted.background_gradient);
    assert_eq!(painted.background_gradient_angle, 45.0);
    painted.validate(KEYS).expect("the colors read");
    let mut broken = painted.clone();
    broken.background_gradient_from = "#zz".into();
    assert!(broken.validate(KEYS).is_err());
    let json = serde_json::to_string(&painted).expect("the settings write");
    assert!(
        json.contains(r##""background_gradient_from":"#202030cc""##),
        "{json}"
    );
}

#[test]
fn shortcuts_keep_the_keys_a_command_takes_and_refuse_what_no_keymap_holds() {
    let chosen: Settings =
        serde_json::from_str(r#"{"shortcuts":{"clear":["ctrl-alt-l"],"quit":[]}}"#)
            .expect("shortcuts read");
    chosen
        .validate(KEYS)
        .expect("a free key and a command left without one");
    assert_eq!(chosen.shortcuts["clear"], ["ctrl-alt-l"]);
    for refused in [
        r#"{"shortcuts":{"fly":["ctrl-alt-l"]}}"#,
        r#"{"shortcuts":{"clear":["ctrl-"]}}"#,
        r#"{"shortcuts":{"clear":["ctrl-alt-l"],"find":["ctrl-alt-l"]}}"#,
    ] {
        let settings: Settings = serde_json::from_str(refused).expect("it parses");
        assert!(settings.validate(KEYS).is_err(), "{refused}");
    }
}

#[test]
fn a_mask_and_the_pictures_opacity_keep_their_figures() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert_eq!(settings.background_image_opacity, 1.0);
    assert!(!settings.background_mask);
    assert_eq!(settings.background_mask_angle, 90.0);
    assert_eq!(settings.background_mask_size, PictureSize::Cover);
    assert_eq!(
        settings.background_mask_position,
        PicturePosition::default()
    );
    assert_eq!(settings.background_mask_stops, "transparent, black");
    let masked: Settings = serde_json::from_str(
        r##"{"background_image_opacity":0.25,"background_mask":true,"background_mask_angle":90,"background_mask_size":"40% 100%","background_mask_position":"right top","background_mask_stops":"transparent, black, black"}"##,
    )
    .expect("an opacity and a mask");
    masked.validate(KEYS).expect("they are in range");
    assert_eq!(masked.background_mask_size.to_string(), "40% 100%");
    assert_eq!(masked.background_mask_position.to_string(), "right top");
    let mut broken = masked.clone();
    broken.background_mask_stops = "black".into();
    assert!(broken.validate(KEYS).is_err(), "one stop is no mask");
    let json = serde_json::to_string(&masked).expect("the settings write");
    assert!(
        json.contains(r##""background_image_opacity":0.25"##),
        "{json}"
    );
    assert!(
        json.contains(r##""background_mask_stops":"transparent, black, black""##),
        "{json}"
    );
    assert!(
        json.contains(r##""background_mask_size":"40% 100%""##),
        "{json}"
    );
    assert!(
        json.contains(r##""background_mask_position":"right top""##),
        "{json}"
    );
}

mod shell;
