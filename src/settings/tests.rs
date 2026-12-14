use std::{env, ffi::OsStr};

use super::*;

#[test]
fn defaults_are_valid() {
    Settings::default().validate().expect("defaults pass");
}

#[test]
fn a_file_without_middle_close_leaves_it_on() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert!(settings.middle_close, "a middle press closes a row");
}

#[test]
fn a_file_without_session_strip_leaves_it_off() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert!(!settings.session_strip, "the strip waits to be asked for");
}

#[test]
fn edge_grounds_extend_unless_a_file_says_false() {
    let read = |json: &str| serde_json::from_str::<Settings>(json).expect("a switch reads");
    assert!(read("{}").extend_padding_background);
    assert!(!read(r#"{"extend_padding_background": false}"#).extend_padding_background);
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
    let error = settings.validate().expect_err("2.5 is too tall");
    assert_eq!(error.to_string(), "line_height is 2.5, outside 1 to 2");
    let settings = Settings {
        font_weight: 950.0,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("950 is past black");
    assert_eq!(error.to_string(), "font_weight is 950, outside 100 to 900");
    let settings = Settings {
        scrollback: 100_001,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("too many lines");
    assert_eq!(
        error.to_string(),
        "scrollback is 100001, outside 0 to 100000"
    );
    let settings = Settings {
        window_width: 50.0,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("too narrow");
    assert_eq!(
        error.to_string(),
        "window_width is 50, outside 100 to 16384"
    );
    let settings = Settings {
        panel_width: 1000.0,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("too wide");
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
    named.validate().expect("named families pass");
    let empty = Settings {
        font_fallbacks: vec!["Kaiti SC".into(), String::new()],
        ..Settings::default()
    };
    let error = empty.validate().expect_err("an empty family");
    assert_eq!(error.to_string(), "font_fallbacks holds an empty family");
}

#[test]
fn a_shell_names_a_program_or_none() {
    let shell = |shell: &str| Settings {
        shell: shell.into(),
        ..Settings::default()
    };
    let new = |value: &str| {
        let settings = shell(value);
        settings
            .validate()
            .and_then(|()| settings.found(&Settings::default()))
    };
    assert!(new("").is_ok(), "the login shell");
    let named = if cfg!(windows) { "cmd" } else { "sh" };
    assert!(new(named).is_ok(), "a name on PATH");
    let missing = env::temp_dir().join(format!("elyterminal-no-shell-{}", std::process::id()));
    let missing = missing.to_str().expect("UTF-8");
    let gone = shell(missing);
    gone.validate()
        .expect("a program that left does not stop the start");
    gone.found(&gone)
        .expect("an unchanged one blocks no other edit");
    let error = new(missing).expect_err("no file");
    let said = format!("shell is {missing:?}, which names no program");
    assert_eq!(error.to_string(), said);
    assert!(new("bin/sh").is_err(), "a relative path");
    for relative in ["bin/sh", ".", "..", "bin/", "bin/."] {
        let error = shell(relative).validate().expect_err(relative).to_string();
        assert!(
            error.contains("neither a full path nor a bare name"),
            "{error}"
        );
    }
    #[cfg(unix)]
    {
        let sh = find("sh", OsStr::new("/bin"), false).expect("sh");
        assert_eq!(sh, "/bin/sh");
        let root = OsStr::new("/");
        assert!(
            find("bin/sh", root, false).is_err(),
            "a relative path, though / holds bin/sh"
        );
        assert!(new("/bin/sh").is_ok());
        assert!(new("/bin").is_err(), "a folder");
        // A file of its own, since a machine's /etc/hosts may carry an execute bit.
        let plain = std::env::temp_dir().join(format!("ely-plain-{}", std::process::id()));
        std::fs::write(&plain, "text").expect("a plain file");
        let refused = new(plain.to_str().expect("UTF-8")).is_err();
        std::fs::remove_file(&plain).expect("the file goes");
        assert!(refused, "a file that does not run");
    }
}

#[cfg(unix)]
#[test]
fn a_shell_runs_for_this_user_from_a_full_folder() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let folder = std::env::temp_dir().join(format!("elyterminal-shell-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a test folder");
    let file = folder.join("review-shell");
    fs::write(&file, "#!/bin/sh\n").expect("a script");
    // Root may run what any execute bit allows.
    let root = unsafe { libc::geteuid() } == 0;
    for (mode, runs) in [(0o644, false), (0o641, root), (0o755, true)] {
        fs::set_permissions(&file, fs::Permissions::from_mode(mode)).expect("a mode");
        assert_eq!(program(&file), runs, "mode {mode:o}");
    }
    let found = find("review-shell", folder.as_os_str(), false).expect("a program");
    assert_eq!(Path::new(&found), file);
}

#[test]
fn exe_joins_only_a_name_without_an_extension() {
    use std::fs;
    let folder = env::temp_dir().join(format!("elyterminal-exe-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a test folder");
    let file = folder.join("review.exe");
    fs::write(&file, "").expect("a program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("755");
    }
    let folders = folder.as_os_str();
    for name in ["review", "review.exe"] {
        let found = find(name, folders, true).expect("review.exe");
        assert_eq!(Path::new(&found), file, "{name}");
    }
    assert!(
        find("review.com", folders, true).is_err(),
        "its own extension"
    );
    assert!(
        find("review", folders, false).is_err(),
        "no .exe off Windows"
    );
    fs::remove_dir_all(&folder).expect("cleanup");
}

#[cfg(target_os = "linux")]
#[test]
fn a_program_at_a_path_not_in_utf_8_counts_for_none() {
    use std::{
        ffi::OsString,
        fs,
        os::unix::{ffi::OsStringExt, fs::PermissionsExt},
        path::PathBuf,
    };
    let folder = env::temp_dir().join(format!("elyterminal-bytes-{}-", std::process::id()));
    let mut name = folder.into_os_string().into_vec();
    name.push(0xff);
    let folder = PathBuf::from(OsString::from_vec(name));
    fs::create_dir_all(&folder).expect("a folder named in raw bytes");
    let file = folder.join("review-shell");
    fs::write(&file, "#!/bin/sh\n").expect("a script");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("755");
    assert!(program(&file), "the file runs");
    let error = find("review-shell", folder.as_os_str(), false).expect_err("not UTF-8");
    assert!(error.to_string().ends_with("which is not UTF-8"), "{error}");
    fs::remove_dir_all(&folder).expect("cleanup");
}

#[test]
fn a_relative_folder_counts_for_none() {
    // Tests run in the crate, whose scripts folder holds a program.
    let scripts = OsStr::new("scripts");
    assert!(program(Path::new("scripts/linux.sh")));
    assert!(find("linux.sh", scripts, false).is_err());
}

#[test]
fn a_nan_is_out_of_range() {
    let settings = Settings {
        font_size: f32::NAN,
        ..Settings::default()
    };
    assert!(settings.validate().is_err());
}

#[test]
fn an_unknown_theme_fails() {
    let settings = Settings {
        dark_theme: Some(String::new()),
        ..Settings::default()
    };
    assert_eq!(
        settings.validate().expect_err("empty").to_string(),
        "dark_theme is \"\", no built-in or custom theme"
    );
    let settings = Settings {
        theme: "mocha".into(),
        ..Settings::default()
    };
    assert_eq!(
        settings.validate().expect_err("unknown").to_string(),
        "theme is \"mocha\", no built-in or custom theme"
    );
}

#[test]
fn start_in_a_folder_needs_one_that_exists_at_a_full_path() {
    let mut settings: Settings =
        serde_json::from_str(r#"{"start_in": "folder"}"#).expect("a known choice");
    assert!(settings.validate().is_err(), "Folder with none named");
    let gone = env::temp_dir().join(format!("elyterminal-gone-{}", std::process::id()));
    let was = Settings::default();
    settings.start_folder = "relative/folder".into();
    assert!(settings.validate().is_err(), "a relative folder");
    settings.start_folder = gone.display().to_string();
    settings
        .validate()
        .expect("a folder that left does not stop the start");
    assert!(settings.found(&was).is_err(), "a gone folder typed anew");
    settings
        .found(&settings.clone())
        .expect("an unchanged one blocks no other edit");
    settings.start_folder = env::temp_dir().display().to_string();
    settings.validate().expect("a folder that exists");
    settings.found(&was).expect("a folder that exists");
    settings.start_in = StartIn::Home;
    settings.start_folder = gone.display().to_string();
    assert!(
        settings.found(&was).is_err(),
        "a folder kept for later is checked too"
    );
    settings.start_folder.clear();
    settings.validate().expect("home, no folder");
}

#[test]
fn a_window_left_unmaximized_writes_no_maximized_field() {
    let settings: Settings = serde_json::from_str("{}").expect("every field has a default");
    assert!(!settings.window_maximized, "a first start is not maximized");
    let text = serde_json::to_string(&settings).expect("settings write");
    assert!(!text.contains("window_maximized"), "0.2.9 reads it");
    let maximized = Settings {
        window_maximized: true,
        ..Settings::default()
    };
    let text = serde_json::to_string(&maximized).expect("settings write");
    assert!(text.contains("\"window_maximized\":true"));
    let read: Settings = serde_json::from_str(&text).expect("it reads back");
    assert!(read.window_maximized);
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
        .validate()
        .expect_err("past every screen");
    assert_eq!(
        error.to_string(),
        "window_place is 40000, outside -32768 to 32768"
    );
    let error = place("", 0.0, 0.0).validate().expect_err("no display");
    assert_eq!(error.to_string(), "window_place names no display");
    place("d", -2560.0, -200.0)
        .validate()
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
    settings.validate().expect("a custom theme by its id");
    let gone = Settings {
        custom_themes: Vec::new(),
        ..settings.clone()
    };
    assert_eq!(
        gone.validate().expect_err("no such theme").to_string(),
        "theme is \"custom-1\", no built-in or custom theme"
    );
    let twice = Settings {
        custom_themes: vec![mine.clone(), mine],
        ..settings
    };
    assert_eq!(
        twice.validate().expect_err("one id twice").to_string(),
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
        image("a.png").validate().expect_err("relative").to_string(),
        "background_image is \"a.png\", not a full path"
    );
    let dir = std::env::temp_dir();
    let missing = dir.join("elyterminal-no-such-image.png");
    let missing = missing.to_str().expect("utf-8");
    image(missing)
        .validate()
        .expect("a picture that left does not stop the start");
    let was = Settings::default();
    assert!(image(missing).found(&was).is_err(), "no file there");
    let folder = dir.to_str().expect("utf-8");
    assert!(image(folder).found(&was).is_err(), "a folder is no picture");
    let file = dir.join("elyterminal-background.png");
    std::fs::write(&file, b"\x89PNG").expect("a file");
    image(file.to_str().expect("utf-8"))
        .validate()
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
    named.validate().expect("16 px passes");
    for size in [11, 17] {
        let settings = Settings {
            interface_size: size,
            ..Settings::default()
        };
        let error = settings.validate().expect_err("outside 12 to 16");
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
    painted.validate().expect("the colors read");
    let mut broken = painted.clone();
    broken.background_gradient_from = "#zz".into();
    assert!(broken.validate().is_err());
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
        .validate()
        .expect("a free key and a command left without one");
    assert_eq!(chosen.shortcuts["clear"], ["ctrl-alt-l"]);
    for refused in [
        r#"{"shortcuts":{"fly":["ctrl-alt-l"]}}"#,
        r#"{"shortcuts":{"clear":["ctrl-"]}}"#,
        r#"{"shortcuts":{"clear":["ctrl-alt-l"],"find":["ctrl-alt-l"]}}"#,
    ] {
        let settings: Settings = serde_json::from_str(refused).expect("it parses");
        assert!(settings.validate().is_err(), "{refused}");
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
    masked.validate().expect("they are in range");
    assert_eq!(masked.background_mask_size.to_string(), "40% 100%");
    assert_eq!(masked.background_mask_position.to_string(), "right top");
    let mut broken = masked.clone();
    broken.background_mask_stops = "black".into();
    assert!(broken.validate().is_err(), "one stop is no mask");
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
