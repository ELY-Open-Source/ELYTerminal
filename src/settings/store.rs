use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use anyhow::Context as _;
use gpui::{App, Global};

use super::Settings;

/// The settings in force and the file they live in; the only writer of that file.
pub struct SettingsStore {
    settings: Settings,
    path: PathBuf,
}

impl Global for SettingsStore {}

impl SettingsStore {
    /// Loads `settings.json` from the folder `stored` names into the app.
    pub fn init(cx: &mut App) -> anyhow::Result<()> {
        let stored = crate::stored::stored()?;
        match &stored.data {
            Some(data) => log::info!(
                "settings: keeping data in {} beside the executable",
                data.display()
            ),
            None => log::info!(
                "settings: no data folder beside the executable; settings in {}, shell integration in {}",
                stored.settings.display(),
                stored.shell_integration.display()
            ),
        }
        let path = stored.settings.clone();
        let settings = load(&path)?;
        fonts(&settings, cx)
            .with_context(|| format!("settings: {} holds a bad value", path.display()))?;
        cx.set_global(Self { settings, path });
        Ok(())
    }

    /// A store of `settings` saving to `path`, for tests that change it.
    #[cfg(test)]
    pub(crate) fn new(settings: Settings, path: PathBuf) -> Self {
        Self { settings, path }
    }

    pub fn get(cx: &App) -> &Settings {
        &cx.global::<Self>().settings
    }

    /// Applies `edit`, checks the result and saves it; a bad edit changes nothing.
    pub fn update(cx: &mut App, edit: impl FnOnce(&mut Settings)) -> anyhow::Result<()> {
        let store = cx.global::<Self>();
        let mut next = store.settings.clone();
        edit(&mut next);
        if next == store.settings {
            return Ok(());
        }
        next.validate()?;
        next.found(&store.settings)?;
        let (was, now) = (&store.settings, &next);
        if (
            &now.font_family,
            &now.font_fallbacks,
            &now.cjk_font,
            &now.interface_font,
        ) != (
            &was.font_family,
            &was.font_fallbacks,
            &was.cjk_font,
            &was.interface_font,
        ) {
            fonts(&next, cx)?;
        }
        save(&store.path, &next, "settings")?;
        cx.global_mut::<Self>().settings = next;
        Ok(())
    }
}

/// Checks the terminal can load its family and each fallback; the error names the field.
fn fonts(settings: &Settings, cx: &App) -> anyhow::Result<()> {
    let fallbacks = settings
        .font_fallbacks
        .iter()
        .map(|family| ("font_fallbacks", family));
    let interface = (!settings.interface_font.is_empty())
        .then_some(("interface_font", &settings.interface_font));
    let cjk = (!settings.cjk_font.is_empty()).then_some(("cjk_font", &settings.cjk_font));
    let first = std::iter::once(("font_family", &settings.font_family));
    for (field, family) in first.chain(fallbacks).chain(cjk).chain(interface) {
        crate::term::load_font(&gpui::font(family.clone()), cx.text_system())
            .with_context(|| field.to_string())?;
    }
    Ok(())
}

/// The file's settings; defaults when there is no file. A file that fails to read or check is an error.
pub fn load(path: &Path) -> anyhow::Result<Settings> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            log::info!("settings: no file at {}, defaults", path.display());
            return Ok(Settings::default());
        }
        Err(error) => {
            return Err(error).with_context(|| format!("settings: cannot read {}", path.display()));
        }
    };
    let mut reader = serde_json::Deserializer::from_str(&text);
    let mut settings: Settings =
        serde_path_to_error::deserialize(&mut reader).map_err(|error| {
            anyhow::anyhow!(
                "settings: {} does not parse at `{}`: {}",
                path.display(),
                error.path(),
                error.inner()
            )
        })?;
    reader
        .end()
        .with_context(|| format!("settings: {} does not parse", path.display()))?;
    for (name, field) in [
        ("drag_sessions", &mut settings.dropped_drag_sessions),
        ("session_menu", &mut settings.dropped_session_menu),
        ("files_menu", &mut settings.dropped_files_menu),
    ] {
        if field.take().is_some() {
            log::info!(
                "settings: {} holds {name}, which 0.2.9 dropped",
                path.display()
            );
        }
    }
    settings
        .validate()
        .with_context(|| format!("settings: {} holds a bad value", path.display()))?;
    log::info!("settings: loaded {}", path.display());
    Ok(settings)
}

/// Writes `value` as JSON to a temp file beside `path`, then renames it over `path`; errors name `owner`.
pub fn save(path: &Path, value: &impl serde::Serialize, owner: &str) -> anyhow::Result<()> {
    let folder = path
        .parent()
        .with_context(|| format!("{owner}: {} has no folder", path.display()))?;
    crate::stored::make(folder, owner)?;
    let mut text =
        serde_json::to_string_pretty(value).with_context(|| format!("{owner}: cannot encode"))?;
    text.push('\n');
    let count = SAVES.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("json.{}-{count}.tmp", std::process::id()));
    let written = write_new(&temp, &text, owner).and_then(|()| {
        fs::rename(&temp, path).with_context(|| {
            format!(
                "{owner}: cannot rename {} over {}",
                temp.display(),
                path.display()
            )
        })
    });
    if let Err(error) = written {
        if temp.exists()
            && let Err(left) = fs::remove_file(&temp)
        {
            log::error!("{owner}: {} stays behind: {left}", temp.display());
        }
        return Err(error);
    }
    log::info!("{owner}: saved {}", path.display());
    Ok(())
}

/// Creates new `temp` and writes `text` to the disk.
fn write_new(temp: &Path, text: &str, owner: &str) -> anyhow::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temp)
        .with_context(|| format!("{owner}: cannot create {}", temp.display()))?;
    file.write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .with_context(|| format!("{owner}: cannot write {}", temp.display()))
}

/// Saves made by this process, so each temp file has its own name.
static SAVES: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::CursorStyle;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("elyterminal-{name}-{}", std::process::id()));
        if folder.exists() {
            fs::remove_dir_all(&folder).expect("a stale test folder goes");
        }
        folder
    }

    #[test]
    fn no_file_gives_defaults() {
        let path = folder("none").join("settings.json");
        assert_eq!(load(&path).expect("defaults"), Settings::default());
    }

    #[test]
    fn a_saved_file_loads_back_and_leaves_no_temp() {
        let folder = folder("round");
        let path = folder.join("settings.json");
        let settings = Settings {
            font_size: 15.5,
            cursor_style: CursorStyle::Bar,
            dark_theme: Some("catppuccin-latte".into()),
            ..Settings::default()
        };
        save(&path, &settings, "settings").expect("saves");
        assert_eq!(load(&path).expect("loads"), settings);
        assert!(!path.with_extension("json.tmp").exists());
        fs::remove_dir_all(folder).expect("cleanup");
    }

    #[test]
    fn overlapping_saves_leave_one_whole_file() {
        let folder = folder("overlap");
        let path = folder.join("settings.json");
        let writers: Vec<_> = (0..4)
            .map(|writer| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for round in 0..50 {
                        let settings = Settings {
                            scrollback: writer * 1000 + round,
                            ..Settings::default()
                        };
                        save(&path, &settings, "settings").expect("each save lands");
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().expect("a writer finishes");
        }
        let settings = load(&path).expect("the file is whole");
        assert_eq!(settings.scrollback % 1000, 49);
        let left: Vec<_> = fs::read_dir(&folder).expect("folder").collect();
        assert_eq!(left.len(), 1, "only settings.json remains");
        fs::remove_dir_all(folder).expect("cleanup");
    }

    #[test]
    fn a_failed_rename_names_its_step_and_leaves_no_temp() {
        let folder = folder("rename");
        let path = folder.join("settings.json");
        fs::create_dir_all(path.join("inside")).expect("a folder where the file goes");
        let error =
            save(&path, &Settings::default(), "settings").expect_err("the folder is in the way");
        assert!(format!("{error:#}").contains("cannot rename"), "{error:#}");
        let left: Vec<_> = fs::read_dir(&folder).expect("folder").collect();
        assert_eq!(left.len(), 1, "only the folder in the way remains");
        fs::remove_dir_all(folder).expect("cleanup");
    }

    #[test]
    fn a_missing_field_takes_its_default() {
        let folder = folder("partial");
        let path = folder.join("settings.json");
        fs::create_dir_all(&folder).expect("folder");
        fs::write(&path, r#"{ "font_size": 16.0 }"#).expect("write");
        let settings = load(&path).expect("loads");
        assert_eq!(settings.font_size, 16.0);
        assert_eq!(settings.theme, Settings::default().theme);
        fs::remove_dir_all(folder).expect("cleanup");
    }

    #[test]
    fn a_bad_file_is_an_error_naming_it() {
        let folder = folder("bad");
        let path = folder.join("settings.json");
        fs::create_dir_all(&folder).expect("folder");
        fs::write(&path, "{ font_size: ").expect("write");
        let error = load(&path).expect_err("does not parse");
        assert!(format!("{error:#}").contains("does not parse"));
        assert!(error.to_string().contains("settings.json"));
        let named = |json: &str, field: &str| {
            fs::write(&path, json).expect("write");
            let error = format!("{:#}", load(&path).expect_err(json));
            assert!(error.contains("settings.json"), "{error}");
            assert!(error.contains(field), "{error}");
        };
        named(r#"{ "cursor_style": "beam" }"#, "`cursor_style`");
        named(r#"{ "scrollback": -1 }"#, "`scrollback`");
        named(r#"{ "font_size": "large" }"#, "`font_size`");
        named(r#"{ "font_sise": 12 }"#, "font_sise");
        named(r#"{ "font_size": 12 } x"#, "trailing characters");
        fs::remove_dir_all(folder).expect("cleanup");
    }

    #[test]
    fn a_0_2_8_file_loads_without_the_dropped_switches_and_saves_without_them() {
        let folder = folder("dropped");
        let path = folder.join("settings.json");
        fs::create_dir_all(&folder).expect("folder");
        let old = r#"{ "font_size": 16.0, "drag_sessions": false, "session_menu": false, "files_menu": true }"#;
        fs::write(&path, old).expect("write");
        let settings = load(&path).expect("a 0.2.8 file loads");
        let sized = Settings {
            font_size: 16.0,
            ..Settings::default()
        };
        assert_eq!(settings, sized, "the switches leave nothing behind");
        save(&path, &settings, "settings").expect("saves");
        let saved = fs::read_to_string(&path).expect("read");
        for dropped in ["drag_sessions", "session_menu", "files_menu"] {
            assert!(!saved.contains(dropped), "{dropped} stays out of {saved}");
        }
        // 0.2.8 refused these files; 0.2.9 refuses them alike.
        for (json, named) in [
            (r#"{ "files_menu": true, "file_menu": true }"#, "file_menu"),
            (r#"{ "file_menu": 1e400 }"#, "file_menu"),
            (
                r#"{ "files_menu": true, "files_menu": false }"#,
                "duplicate field",
            ),
            (r#"{ "files_menu": null }"#, "`files_menu`"),
            (r#"{ "session_menu": "yes" }"#, "`session_menu`"),
        ] {
            fs::write(&path, json).expect("write");
            let error = format!("{:#}", load(&path).expect_err(json));
            assert!(error.contains(named), "{json}: {error}");
        }
        fs::remove_dir_all(folder).expect("cleanup");
    }

    #[test]
    fn a_file_naming_paths_that_left_loads_and_stays_as_it_was() {
        let folder = folder("left-paths");
        let path = folder.join("settings.json");
        fs::create_dir_all(&folder).expect("folder");
        let gone = folder.join("left");
        let gone = gone.to_str().expect("text");
        let json = serde_json::json!({
            "shell": gone,
            "start_in": "folder",
            "start_folder": gone,
            "background_image": gone,
            "profiles": [{ "name": "Left", "command": gone, "folder": gone }],
        })
        .to_string();
        fs::write(&path, &json).expect("write");
        let settings = load(&path).expect("a path that left does not stop the start");
        assert_eq!(settings.shell, gone);
        assert_eq!(fs::read_to_string(&path).expect("read"), json, "untouched");
        fs::write(&path, r#"{ "shell": "bin/sh" }"#).expect("write");
        let error = format!("{:#}", load(&path).expect_err("a relative shell"));
        assert!(error.contains("shell"), "{error}");
        fs::remove_dir_all(folder).expect("cleanup");
    }

    #[test]
    fn a_bad_value_is_an_error_naming_the_field() {
        let folder = folder("range");
        let path = folder.join("settings.json");
        fs::create_dir_all(&folder).expect("folder");
        fs::write(&path, r#"{ "background_opacity": -0.1 }"#).expect("write");
        let error = load(&path).expect_err("past clear");
        assert!(format!("{error:#}").contains("background_opacity is -0.1"));
        fs::remove_dir_all(folder).expect("cleanup");
    }
}
