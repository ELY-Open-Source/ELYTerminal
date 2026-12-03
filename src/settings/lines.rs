//! Text a one-line field shows holds no line break, since Ely's field turns one into a space.

use serde_json::Value;

use super::Settings;

/// `value` without `\n` or `\r`; the error names `field`.
pub fn one_line(field: &str, value: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        !value.contains(['\n', '\r']),
        "{field} is {value:?}, with a line break, which a one-line field cannot show"
    );
    Ok(())
}

/// `value` with each line break a space, as Ely's one-line field shows it.
pub fn flat(value: &str) -> String {
    value.replace(['\n', '\r'], " ")
}

/// Text the settings window shows in a field of several lines: a snippet's text, and off Windows a profile's command line.
#[cfg(not(windows))]
const LINES: &[(&str, &str)] = &[("profiles", "command"), ("snippets", "text")];
/// On Windows `CommandLineToArgvW` keeps a line break inside a word, so a command line takes one line.
#[cfg(windows)]
const LINES: &[(&str, &str)] = &[("snippets", "text")];

/// The rows a profile's command line field takes.
pub const COMMAND_ROWS: usize = if cfg!(windows) { 1 } else { 4 };

/// Every text value the settings hold but `LINES`, each named by its path in the file.
pub fn check(settings: &Settings) -> anyhow::Result<()> {
    let mut value = serde_json::to_value(settings).expect("the settings serialize");
    for &(list, field) in LINES {
        let items = value[list].as_array_mut().expect("a list");
        items.iter_mut().for_each(|item| item[field] = Value::Null);
    }
    walk("", &value)
}

/// `key` under `path`, as the file nests it.
fn child(path: &str, key: &str) -> String {
    match path {
        "" => key.escape_debug().to_string(),
        _ => format!("{path}.{}", key.escape_debug()),
    }
}

/// Each string under `value`, keys too, at `path`.
fn walk(path: &str, value: &Value) -> anyhow::Result<()> {
    match value {
        Value::String(text) => one_line(path, text),
        Value::Array(items) => (items.iter().enumerate())
            .try_for_each(|(at, item)| walk(&format!("{path}[{at}]"), item)),
        Value::Object(fields) => fields.iter().try_for_each(|(key, field)| {
            let path = child(path, key);
            one_line(&format!("{path}'s key"), key)?;
            walk(&path, field)
        }),
        Value::Null | Value::Bool(_) | Value::Number(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Profile, Snippet};
    use crate::themes::CustomTheme;

    /// Each string leaf under `value`: its path as `walk` names it, and its JSON pointer.
    fn leaves(path: String, pointer: String, value: &Value, out: &mut Vec<(String, String)>) {
        match value {
            Value::String(_) if !multi(&pointer) => out.push((path, pointer)),
            Value::Array(items) => {
                for (at, item) in items.iter().enumerate() {
                    leaves(
                        format!("{path}[{at}]"),
                        format!("{pointer}/{at}"),
                        item,
                        out,
                    );
                }
            }
            Value::Object(fields) => {
                for (key, field) in fields {
                    leaves(child(&path, key), format!("{pointer}/{key}"), field, out);
                }
            }
            Value::String(_) | Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }

    /// Whether `pointer` names a field `LINES` keeps.
    fn multi(pointer: &str) -> bool {
        LINES.iter().any(|(list, field)| {
            let parts: Vec<_> = pointer.split('/').collect();
            parts.len() == 4 && parts[1] == *list && parts[3] == *field
        })
    }

    #[test]
    fn a_key_holding_a_line_break_is_refused_its_path_escaped() {
        let mut value = serde_json::to_value(Settings::default()).expect("serializes");
        value["shortcuts"] = serde_json::json!({ "new\nsession": [] });
        let error = walk("", &value).expect_err("a key").to_string();
        assert!(
            error.starts_with("shortcuts.new\\nsession's key is "),
            "{error}"
        );
    }

    #[test]
    fn a_snippet_s_text_keeps_its_lines_and_a_command_line_off_windows() {
        let script = "/bin/sh -c '# prepare\nexec /bin/sh'";
        let settings = Settings {
            profiles: vec![Profile {
                name: "p".into(),
                command: script.into(),
                folder: String::new(),
            }],
            snippets: vec![Snippet {
                name: "s".into(),
                text: "ls\nrm".into(),
            }],
            ..Settings::default()
        };
        assert_eq!(check(&settings).is_ok(), !cfg!(windows), "{script:?}");
    }

    #[test]
    fn a_line_break_in_any_text_value_is_refused_naming_its_path() {
        let settings = Settings {
            profiles: vec![Profile {
                name: "p".into(),
                command: "/bin/sh".into(),
                folder: "/tmp".into(),
            }],
            snippets: vec![Snippet {
                name: "s".into(),
                text: "ls".into(),
            }],
            custom_themes: vec![CustomTheme::from_ely_dark(&[], "c".into())],
            font_fallbacks: vec!["Menlo".into()],
            ..Settings::default()
        };
        check(&settings).expect("no line break");
        let whole = serde_json::to_value(&settings).expect("serializes");
        let mut found = Vec::new();
        leaves(String::new(), String::new(), &whole, &mut found);
        for path in [
            "font_fallbacks[0]",
            "profiles[0].folder",
            "custom_themes[0].name",
        ] {
            assert!(found.iter().any(|(each, _)| each == path), "{path}");
        }
        for (path, pointer) in found {
            for broken in ["a\nb", "a\rb"] {
                let mut value = whole.clone();
                *value.pointer_mut(&pointer).expect("a leaf") = broken.into();
                // An enum's text names a variant and holds none.
                let Ok(read) = serde_json::from_value::<Settings>(value) else {
                    continue;
                };
                let error = read.validate().expect_err(&path).to_string();
                assert!(error.starts_with(&format!("{path} is ")), "{error}");
            }
        }
    }

    #[test]
    fn the_review_s_values_are_refused() {
        type Put = fn(&mut Settings);
        let cases: [(Put, &str); 3] = [
            (
                |s| s.background_gradient_from = "rgb(255,\n0,0)".into(),
                "background_gradient_from",
            ),
            (
                |s| s.background_mask_stops = "transparent,\rblack".into(),
                "background_mask_stops",
            ),
            (|s| s.font_family = "Probe\nMono".into(), "font_family"),
        ];
        for (put, path) in cases {
            let mut settings = Settings::default();
            put(&mut settings);
            let error = check(&settings).expect_err(path).to_string();
            assert!(error.starts_with(&format!("{path} is ")), "{error}");
        }
    }

    #[test]
    fn flat_makes_each_line_break_a_space() {
        assert_eq!(flat("a\nb"), "a b");
        assert_eq!(flat("a\r\nb"), "a  b");
        assert_eq!(flat("\nMonitor\r").trim(), "Monitor");
        assert_eq!(flat("plain text"), "plain text");
    }
}
