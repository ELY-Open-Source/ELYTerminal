//! Values a one-line field shows hold no line break, since Ely's field turns one into a space.

use super::Settings;

/// `value` without `\n` or `\r`; the error names `field`.
pub fn one_line(field: &str, value: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        !value.contains(['\n', '\r']),
        "{field} is {value:?}, with a line break, which a one-line field cannot show"
    );
    Ok(())
}

/// Every value the settings window shows in a one-line field.
pub fn check(settings: &Settings) -> anyhow::Result<()> {
    one_line("shell", &settings.shell)?;
    one_line("start_folder", &settings.start_folder)?;
    one_line("background_image", &settings.background_image)?;
    for (at, profile) in settings.profiles.iter().enumerate() {
        let parts = [
            ("name", &profile.name),
            ("command", &profile.command),
            ("folder", &profile.folder),
        ];
        for (part, value) in parts {
            one_line(&format!("profiles[{at}].{part}"), value)?;
        }
    }
    for (at, snippet) in settings.snippets.iter().enumerate() {
        one_line(&format!("snippets[{at}].name"), &snippet.name)?;
    }
    for (at, theme) in settings.custom_themes.iter().enumerate() {
        one_line(&format!("custom_themes[{at}].name"), &theme.name)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Profile, Snippet};
    use crate::themes::CustomTheme;

    #[test]
    fn a_line_break_in_a_one_line_value_is_refused_naming_it() {
        let breaks: [fn(&mut Settings, String); 9] = [
            |s, v| s.shell = v,
            |s, v| s.start_folder = v,
            |s, v| s.background_image = v,
            |s, v| {
                s.profiles = vec![Profile {
                    name: v,
                    ..Profile::default()
                }]
            },
            |s, v| {
                s.profiles = vec![Profile {
                    command: v,
                    ..Profile::default()
                }]
            },
            |s, v| {
                s.profiles = vec![Profile {
                    folder: v,
                    ..Profile::default()
                }]
            },
            |s, v| {
                s.snippets = vec![Snippet {
                    name: v,
                    text: String::new(),
                }]
            },
            |s, v| s.custom_themes = vec![CustomTheme::from_ely_dark(&[], v)],
            |s, v| s.shell = v.replace('\n', "\r"),
        ];
        let names = [
            "shell",
            "start_folder",
            "background_image",
            "profiles[0].name",
            "profiles[0].command",
            "profiles[0].folder",
            "snippets[0].name",
            "custom_themes[0].name",
            "shell",
        ];
        for (put, name) in breaks.iter().zip(names) {
            let mut settings = Settings::default();
            put(&mut settings, "/tmp/a b".into());
            check(&settings).expect("no line break");
            put(&mut settings, "/tmp/a\nb".into());
            let error = check(&settings).expect_err(name).to_string();
            assert!(error.starts_with(&format!("{name} is ")), "{error}");
            assert!(error.contains("line break"), "{error}");
            let error = settings.validate().expect_err(name).to_string();
            assert!(error.contains("line break"), "validate checks it: {error}");
        }
    }
}
