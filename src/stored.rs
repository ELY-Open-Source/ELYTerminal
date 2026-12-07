//! Where ELYTerminal keeps what it stores: a `data` folder beside the executable when one lies there, else the platform's folders.

use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

use anyhow::Context as _;

/// The paths of what the app stores.
#[derive(Debug, PartialEq)]
pub struct Stored {
    /// The `data` folder beside the executable, when it holds everything below.
    pub data: Option<PathBuf>,
    pub settings: PathBuf,
    pub sessions: PathBuf,
    pub door: PathBuf,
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

/// `data` beside `exe` when it is a folder, else the platform's config and data folders.
fn beside(exe: &Path) -> anyhow::Result<Stored> {
    let data = exe
        .parent()
        .with_context(|| format!("stored: {} lies in no folder", exe.display()))?
        .join("data");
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
            door: data.join(crate::control::FILE),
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
        door: config.join(crate::control::FILE),
        shell_integration,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Stored, beside};

    #[test]
    fn a_data_folder_beside_the_executable_holds_all_four_and_none_leaves_the_platform_s() {
        let folder =
            std::env::temp_dir().join(format!("elyterminal-stored-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder for the executable");
        let exe = folder.join("elyterminal.exe");
        let config = dirs::config_dir()
            .expect("a config folder")
            .join("ELYTerminal");
        let platform = Stored {
            data: None,
            settings: config.join("settings.json"),
            sessions: config.join("sessions.json"),
            door: config.join("control"),
            shell_integration: dirs::data_local_dir()
                .expect("a data folder")
                .join("ELYTerminal")
                .join("shell-integration"),
        };
        assert_eq!(beside(&exe).expect("the platform's"), platform);
        let data = folder.join("data");
        fs::create_dir(&data).expect("a data folder");
        let kept = Stored {
            data: Some(data.clone()),
            settings: data.join("settings.json"),
            sessions: data.join("sessions.json"),
            door: data.join("control"),
            shell_integration: data.join("shell-integration"),
        };
        assert_eq!(beside(&exe).expect("the data folder's"), kept);
        fs::remove_dir_all(&folder).expect("cleanup");
    }
}
