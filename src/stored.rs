//! Where ELYTerminal keeps what it stores: a `data` folder beside the executable when one lies there, else the platform's folders.

use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

use std::io::ErrorKind;

use anyhow::{Context as _, bail};

/// The paths of what the app stores.
#[derive(Debug, PartialEq)]
pub struct Stored {
    /// The `data` folder beside the executable, when it holds everything below.
    pub data: Option<PathBuf>,
    pub settings: PathBuf,
    pub sessions: PathBuf,
    pub shell_integration: PathBuf,
}

static STORED: OnceLock<Stored> = OnceLock::new();

/// The paths for this executable, taken once for the process.
pub fn stored() -> anyhow::Result<&'static Stored> {
    if let Some(stored) = STORED.get() {
        return Ok(stored);
    }
    let exe = std::env::current_exe().context("stored: this executable's path does not read")?;
    let stored = beside(&exe)?;
    Ok(STORED.get_or_init(|| stored))
}

/// Creates `folder` for `owner`; inside a `data` folder one level at a time below it, so a `data` folder that is gone is never made again.
pub fn make(folder: &Path, owner: &str) -> anyhow::Result<()> {
    made(stored()?.data.as_deref(), folder, owner)
}

fn made(data: Option<&Path>, folder: &Path, owner: &str) -> anyhow::Result<()> {
    let Some((data, inside)) = data.and_then(|data| Some((data, folder.strip_prefix(data).ok()?)))
    else {
        return std::fs::create_dir_all(folder)
            .with_context(|| format!("{owner}: cannot create {}", folder.display()));
    };
    let gone = || {
        format!(
            "{owner}: the data folder {} is gone and is not made again",
            data.display()
        )
    };
    let mut at = data.to_path_buf();
    let Some(_) = inside.components().next() else {
        return match std::fs::metadata(data) {
            Ok(found) if found.is_dir() => Ok(()),
            Ok(_) => bail!(
                "{owner}: the data folder {} is not a folder",
                data.display()
            ),
            Err(error) if error.kind() == ErrorKind::NotFound => Err(anyhow::Error::msg(gone())),
            Err(error) => {
                Err(error).with_context(|| format!("{owner}: {} does not read", data.display()))
            }
        };
    };
    for part in inside.components() {
        at.push(part);
        match std::fs::create_dir(&at) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists && at.is_dir() => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Err(error).with_context(gone);
            }
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("{owner}: cannot create {}", at.display()));
            }
        }
    }
    Ok(())
}

/// `data` beside `exe`'s real file, or beside its `.app` bundle, when it is a folder; else the platform's config and data folders.
fn beside(exe: &Path) -> anyhow::Result<Stored> {
    let real = dunce::canonicalize(exe)
        .with_context(|| format!("stored: {} does not resolve", exe.display()))?;
    let mut folder = real
        .parent()
        .with_context(|| format!("stored: {} lies in no folder", real.display()))?;
    if folder.ends_with(Path::new("Contents").join("MacOS"))
        && let Some(bundle) = folder.parent().and_then(Path::parent)
        && bundle
            .extension()
            .is_some_and(|extension| extension == "app")
    {
        folder = bundle
            .parent()
            .with_context(|| format!("stored: {} lies in no folder", bundle.display()))?;
    }
    let data = folder.join("data");
    let folder = match std::fs::metadata(&data) {
        Ok(found) => found.is_dir(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => {
            return Err(error).with_context(|| format!("stored: {} does not read", data.display()));
        }
    };
    if folder {
        return Ok(Stored {
            settings: data.join("settings.json"),
            sessions: data.join("sessions.json"),
            shell_integration: data.join("shell-integration"),
            data: Some(data),
        });
    }
    let config = dirs::config_dir()
        .context("stored: the platform names no config folder")?
        .join("ELYTerminal");
    let shell_integration = dirs::data_local_dir()
        .context("stored: the platform names no data folder")?
        .join("ELYTerminal")
        .join("shell-integration");
    Ok(Stored {
        data: None,
        settings: config.join("settings.json"),
        sessions: config.join("sessions.json"),
        shell_integration,
    })
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use super::{Stored, beside, made};

    /// A new folder of its own for `name`, its real path.
    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("elyterminal-stored-{name}-{}", std::process::id()));
        if folder.exists() {
            fs::remove_dir_all(&folder).expect("an old folder goes");
        }
        fs::create_dir_all(&folder).expect("a folder");
        dunce::canonicalize(&folder).expect("its real path")
    }

    fn program(at: &std::path::Path) -> PathBuf {
        fs::create_dir_all(at.parent().expect("a folder")).expect("its folder");
        fs::write(at, "").expect("a program");
        at.to_path_buf()
    }

    fn kept(data: PathBuf) -> Stored {
        Stored {
            settings: data.join("settings.json"),
            sessions: data.join("sessions.json"),
            shell_integration: data.join("shell-integration"),
            data: Some(data),
        }
    }

    #[test]
    fn a_data_folder_beside_the_executable_holds_all_four_and_none_leaves_the_platform_s() {
        let folder = folder("beside");
        let exe = program(&folder.join("elyterminal.exe"));
        let config = dirs::config_dir()
            .expect("a config folder")
            .join("ELYTerminal");
        let platform = Stored {
            data: None,
            settings: config.join("settings.json"),
            sessions: config.join("sessions.json"),
            shell_integration: dirs::data_local_dir()
                .expect("a data folder")
                .join("ELYTerminal")
                .join("shell-integration"),
        };
        assert_eq!(beside(&exe).expect("the platform's"), platform);
        let data = folder.join("data");
        fs::create_dir(&data).expect("a data folder");
        assert_eq!(beside(&exe).expect("the data folder's"), kept(data));
        fs::remove_dir_all(&folder).expect("cleanup");
    }

    #[test]
    fn in_a_mac_bundle_the_data_folder_lies_beside_the_bundle_not_inside() {
        let folder = folder("bundle");
        let macos = folder
            .join("ELYTerminal.app")
            .join("Contents")
            .join("MacOS");
        let exe = program(&macos.join("elyterminal"));
        fs::create_dir(macos.join("data")).expect("a data folder inside the bundle");
        assert_eq!(beside(&exe).expect("the platform's").data, None);
        let data = folder.join("data");
        fs::create_dir(&data).expect("a data folder beside the bundle");
        assert_eq!(beside(&exe).expect("the data folder's"), kept(data));
        fs::remove_dir_all(&folder).expect("cleanup");
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_executable_takes_the_data_folder_beside_its_real_file() {
        let folder = folder("link");
        let exe = program(&folder.join("real").join("elyterminal"));
        let link = folder.join("link");
        fs::create_dir(&link).expect("a folder for the link");
        fs::create_dir(link.join("data")).expect("a data folder beside the link");
        std::os::unix::fs::symlink(&exe, link.join("elyterminal")).expect("a link");
        assert_eq!(
            beside(&link.join("elyterminal"))
                .expect("the platform's")
                .data,
            None
        );
        let data = folder.join("real").join("data");
        fs::create_dir(&data).expect("a data folder beside the real file");
        assert_eq!(
            beside(&link.join("elyterminal")).expect("the real file's"),
            kept(data)
        );
        fs::remove_dir_all(&folder).expect("cleanup");
    }

    #[test]
    fn a_data_folder_removed_while_running_is_named_and_never_made_again() {
        let folder = folder("gone");
        let data = folder.join("data");
        let inside = data.join("shell-integration").join("pwsh");
        for wanted in [&data, &inside] {
            let error = made(Some(&data), wanted, "settings").expect_err("data is gone");
            assert!(
                format!("{error:#}").contains(&data.display().to_string()),
                "{error:#}"
            );
            assert!(!data.exists(), "data is not made again");
        }
        fs::create_dir(&data).expect("data back");
        made(Some(&data), &inside, "shell integration").expect("a folder inside data is made");
        assert!(inside.is_dir());
        fs::remove_dir_all(&data).expect("data goes while running");
        let error = made(Some(&data), &inside, "shell integration").expect_err("data is gone");
        assert!(
            format!("{error:#}").contains(&data.display().to_string()),
            "{error:#}"
        );
        assert!(
            !data.exists(),
            "a folder inside data does not make data again"
        );
        let elsewhere = folder.join("config");
        made(None, &elsewhere, "settings").expect("the platform's folder is made");
        assert!(elsewhere.is_dir());
        fs::remove_dir_all(&folder).expect("cleanup");
    }
}
