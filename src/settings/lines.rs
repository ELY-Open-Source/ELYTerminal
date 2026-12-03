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

/// Every text value the settings hold, each named by its path in the file.
pub fn check(settings: &Settings) -> anyhow::Result<()> {
    let value = serde_json::to_value(settings).expect("the settings serialize");
    walk("", &value)
}

/// `key` under `path`, as the file nests it.
fn child(path: &str, key: &str) -> String {
    match path {
        "" => key.to_string(),
        _ => format!("{path}.{key}"),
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
            Value::String(_) => out.push((path, pointer)),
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
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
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
