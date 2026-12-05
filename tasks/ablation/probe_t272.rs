use std::{fs, path::PathBuf};

use super::{load, save};
use crate::settings::Settings;

const DROPPED: [&str; 3] = ["drag_sessions", "session_menu", "files_menu"];

fn file(name: &str, json: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("probe-t272")
        .join(name);
    fs::create_dir_all(&folder).expect("probe folder");
    let path = folder.join("settings.json");
    fs::write(&path, json).expect("probe write");
    path
}

fn refused(name: &str, json: &str, named: &str) {
    let error = format!("{:#}", load(&file(name, json)).expect_err(json));
    assert!(error.contains(named), "{json}: {error}");
}

#[test]
fn probe_an_old_file_loads_as_its_other_values() {
    let old = r#"{ "font_size": 16.0, "drag_sessions": false, "session_menu": false, "files_menu": true }"#;
    let settings = load(&file("loads", old)).expect("an old file loads");
    let sized = Settings {
        font_size: 16.0,
        ..Settings::default()
    };
    assert_eq!(settings, sized);
}

#[test]
fn probe_a_save_leaves_the_three_out() {
    let old = r#"{ "drag_sessions": true, "session_menu": true, "files_menu": true }"#;
    let path = file("saves", old);
    let settings = load(&path).expect("an old file loads");
    save(&path, &settings, "probe").expect("saves");
    let saved = fs::read_to_string(&path).expect("probe read");
    for dropped in DROPPED {
        assert!(!saved.contains(dropped), "{dropped} in {saved}");
    }
}

#[test]
fn probe_defaults_hold_none_of_the_three() {
    let json = serde_json::to_string(&Settings::default()).expect("serializes");
    for dropped in DROPPED {
        assert!(!json.contains(dropped), "{dropped} in {json}");
    }
}

#[test]
fn probe_an_unknown_field_is_still_refused_by_name() {
    refused("unknown", r#"{ "files_menu": true, "file_menu": true }"#, "file_menu");
}

#[test]
fn probe_a_wrong_type_is_still_refused_by_name() {
    refused("typed", r#"{ "session_menu": "yes" }"#, "session_menu");
}

#[test]
fn probe_a_repeated_key_is_still_refused() {
    refused(
        "repeated",
        r#"{ "files_menu": true, "files_menu": false }"#,
        "duplicate field",
    );
}
