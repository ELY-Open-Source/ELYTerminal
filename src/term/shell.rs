use std::{
    env, fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::Context as _;
use gpui::{App, Global};

use super::{drop::Quote, pty::Launch};

#[cfg(any(windows, test))]
pub(super) mod cmd;

/// Each script, by its path under the integration folder.
const SCRIPTS: [(&str, &str); 5] = [
    (
        "zsh/.zshenv",
        include_str!("../../assets/shell-integration/zsh/.zshenv"),
    ),
    (
        "bash/elyterminal.bash",
        include_str!("../../assets/shell-integration/bash/elyterminal.bash"),
    ),
    (
        "fish/vendor_conf.d/elyterminal.fish",
        include_str!("../../assets/shell-integration/fish/vendor_conf.d/elyterminal.fish"),
    ),
    (
        "pwsh/elyterminal.ps1",
        include_str!("../../assets/shell-integration/pwsh/elyterminal.ps1"),
    ),
    (
        "wsl/elyterminal.sh",
        include_str!("../../assets/shell-integration/wsl/elyterminal.sh"),
    ),
];

/// The folder the scripts live in, written at start.
pub struct ShellIntegration(pub PathBuf);

impl Global for ShellIntegration {}

impl ShellIntegration {
    /// Writes the scripts into the folder `stored` names and keeps its path.
    pub fn init(cx: &mut App) -> anyhow::Result<()> {
        let dir = crate::stored::stored()?.shell_integration.clone();
        install(&dir)?;
        cx.set_global(Self(dir));
        Ok(())
    }
}

/// Writes the scripts into `dir`, replacing any that differ.
pub fn install(dir: &Path) -> anyhow::Result<()> {
    for (name, text) in SCRIPTS {
        let path = dir.join(name);
        match fs::read_to_string(&path) {
            Ok(kept) if kept == text => continue,
            Ok(_) => {}
            Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => {}
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("shell integration: cannot read {}", path.display()));
            }
        }
        let folder = path
            .parent()
            .context("shell integration: a script has no folder")?;
        crate::stored::make(folder, "shell integration")?;
        fs::write(&path, text)
            .with_context(|| format!("shell integration: cannot write {}", path.display()))?;
        log::info!("shell integration: wrote {}", path.display());
    }
    Ok(())
}

/// Home, which `wsl` takes as its distribution's, or a folder.
pub enum Start {
    Home,
    In(PathBuf),
}

impl From<PathBuf> for Start {
    fn from(folder: PathBuf) -> Self {
        Self::In(folder)
    }
}

/// The Shell a session runs: `shell`, or the default shell's empty one, with why, where it names no program.
pub fn shell_or_default(shell: &str) -> (&str, Option<anyhow::Error>) {
    if shell.is_empty() {
        return (shell, None);
    }
    match crate::settings::gone(shell) {
        Some(gone) => ("", Some(gone)),
        None => (shell, None),
    }
}

/// Start in's `folder`, or home, with why, where it is gone.
pub fn folder_or_home(folder: &str) -> (Start, Option<anyhow::Error>) {
    match crate::settings::start_folder(folder) {
        Ok(folder) => (Start::In(folder), None),
        Err(error) => (Start::Home, Some(error)),
    }
}

/// A program's name, as the integration knows shells.
fn name(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// How a dropped path is typed for the program at `path`.
#[cfg(windows)]
pub(crate) fn quote_for(path: &Path) -> Quote {
    quote(&name(path))
}

/// How a dropped path is typed for the shell `name` names.
fn quote(name: &str) -> Quote {
    match name {
        "pwsh" | "powershell" => Quote::PowerShell,
        "cmd" => Quote::Cmd,
        _ => Quote::Posix,
    }
}

/// `program` with `args` in `folder`, as written: no integration, as `-e` asks.
pub fn command(program: &str, args: &[String], folder: PathBuf) -> anyhow::Result<Launch> {
    anyhow::ensure!(
        !program.is_empty(),
        "shell integration: -e names an empty program"
    );
    // Unix's child finds it after entering the folder, as a shell would.
    #[cfg(unix)]
    let program = program.to_string();
    // Windows finds it in the parent, so as the session would: its folder, then its PATH.
    #[cfg(windows)]
    let program = {
        let named = Path::new(program);
        let program = if named.is_relative() && named.components().count() > 1 {
            folder.join(named).display().to_string()
        } else {
            program.to_string()
        };
        // Relative PATH entries, as the session reads them.
        let path = super::env::path()?;
        let folders = std::iter::once(folder.clone())
            .chain(env::split_paths(&path).map(|entry| folder.join(entry)));
        let folders = env::join_paths(folders).context("shell integration: -e's PATH")?;
        crate::settings::program_path_in(&program, &folders).context("shell integration: -e")?
    };
    log::info!("shell integration: none for {program}, which -e runs as written");
    Ok(Launch {
        quote: quote(&name(Path::new(&program))),
        program: Some((program, args.to_vec())),
        cwd: folder,
        env: Vec::new(),
        reports: false,
    })
}

/// Whether `folder` lies on a share, `\\server\share`.
#[cfg(windows)]
fn unc(folder: &Path) -> bool {
    use std::path::{Component, Prefix};
    let first = folder.components().next();
    matches!(first, Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::UNC(..)))
}

/// The variable handing zsh and bash their session's token.
const TOKEN: &str = "ELY_MARK";

/// A session's token, written on its shell's own marks.
fn fresh() -> anyhow::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)
        .map_err(|error| anyhow::anyhow!("shell integration: no token: {error}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The token a launch's environment hands its shell.
pub(super) fn token(env: &[(String, String)]) -> Option<&str> {
    let (_, token) = env.iter().find(|(name, _)| name == TOKEN)?;
    Some(token)
}

/// How to start `shell` with `args`, or the login shell, at `start`; arguments other than wsl's `-d` run as written.
pub fn launch(
    shell: &str,
    args: &[String],
    start: impl Into<Start>,
    dir: &Path,
) -> anyhow::Result<Launch> {
    anyhow::ensure!(
        !shell.is_empty() || args.is_empty(),
        "shell integration: arguments without a program"
    );
    let start = start.into();
    let cwd = match &start {
        Start::Home => dirs::home_dir().context("shell integration: no home folder")?,
        Start::In(folder) => folder.clone(),
    };
    let path = if shell.is_empty() {
        default_shell()?
    } else {
        let path = crate::settings::program_path(shell).context("shell integration")?;
        crate::settings::console(&path).context("shell integration")?;
        path
    };
    let name = name(Path::new(&path));
    #[cfg(windows)]
    let name = if name == "sh" && git_bash(Path::new(&path)) {
        log::info!("shell integration: {path} is Git for Windows' sh, which runs its bash");
        "bash".to_string()
    } else {
        name
    };
    let distro = match args {
        [flag, distro] if name == "wsl" && (flag == "-d" || flag == "--distribution") => {
            Some(distro.clone())
        }
        _ => None,
    };
    let mut launch = Launch {
        program: (!shell.is_empty()).then(|| (path.clone(), args.to_vec())),
        cwd,
        env: Vec::new(),
        reports: true,
        quote: quote(&name),
    };
    if !args.is_empty() && (distro.is_none() || !cfg!(windows)) {
        launch.reports = false;
        log::info!("shell integration: none for {path} with its arguments, which run as written");
        return Ok(launch);
    }
    let script = |name: &str| dir.join(name).display().to_string();
    match name.as_str() {
        "zsh" => {
            if let Ok(zdotdir) = env::var("ZDOTDIR") {
                launch.env.push(("ELY_ZSH_ZDOTDIR".into(), zdotdir));
            }
            launch.env.push(("ZDOTDIR".into(), script("zsh")));
            launch.env.push((TOKEN.into(), fresh()?));
        }
        "bash" => {
            let rcfile = script("bash/elyterminal.bash");
            launch.program = Some((path.clone(), vec!["--rcfile".into(), rcfile]));
            launch.env.push((TOKEN.into(), fresh()?));
            if cfg!(target_os = "macos") {
                launch.env.push(("ELY_BASH_LOGIN".into(), "1".into()));
            }
        }
        "fish" => {
            let previous = env::var("XDG_DATA_DIRS").unwrap_or_default();
            let rest = if previous.is_empty() {
                "/usr/local/share:/usr/share"
            } else {
                &previous
            };
            #[cfg(not(windows))]
            let ours = dir.display().to_string();
            // MSYS2's fish reads its folders as its runtime names them.
            #[cfg(windows)]
            let ours = {
                let (ours, cygpath) = posix(Path::new(&path), dir)?;
                launch.env.push(("ELY_CYGPATH".into(), cygpath));
                ours
            };
            let data = format!("{ours}:{rest}");
            launch.env.push(("XDG_DATA_DIRS".into(), data));
            launch.env.push(("ELY_FISH_XDG_DATA_DIRS".into(), previous));
        }
        "pwsh" | "powershell" => {
            let file = script("pwsh/elyterminal.ps1").replace('\'', "''");
            launch.program = Some((
                path.clone(),
                vec![
                    "-NoLogo".into(),
                    "-NoExit".into(),
                    "-ExecutionPolicy".into(),
                    "Bypass".into(),
                    "-Command".into(),
                    format!(
                        "try {{ . '{file}' }} catch {{ [Console]::Error.WriteLine(\"ELYTerminal: shell integration failed: $_\"); exit 1 }}"
                    ),
                ],
            ));
            // A bare cmd typed there takes this prompt.
            #[cfg(windows)]
            {
                let prompt = cmd::prompt(super::env::fresh()?.get("PROMPT"), false);
                launch.env.push(("ELY_CMD_PROMPT".into(), prompt));
            }
        }
        // WSL starts the distribution's login shell through the launcher, which loads its integration.
        #[cfg(windows)]
        "wsl" => {
            let launcher = r#"exec /bin/sh "$ELY_WSL/wsl/elyterminal.sh""#;
            let mut args: Vec<String> = ["-e", "/bin/sh", "-c", launcher].map(String::from).into();
            let shared = match &start {
                Start::In(folder) => crate::git::wsl::split(folder),
                Start::Home => None,
            };
            let shared = shared.map(|(share, inside)| (crate::git::wsl::distro(share), inside));
            // The profile's distribution, else a share's own.
            let own = distro
                .as_deref()
                .or(shared.as_ref().map(|(share, _)| *share));
            let cd = match (&start, shared) {
                // Home is the distribution's own, which WSL resolves, not Windows'.
                (Start::Home, _) => Some("~".to_string()),
                (Start::In(_), Some((share, inside))) if Some(share) == own => Some(inside),
                (Start::In(folder), Some(_)) => {
                    log::warn!(
                        "shell integration: {} lies in another distribution",
                        folder.display()
                    );
                    Some("~".to_string())
                }
                // A Windows folder, which WSL maps under /mnt.
                (Start::In(_), None) => None,
            };
            log::info!(
                "shell integration: wsl starts {} in {}",
                own.unwrap_or("its default"),
                cd.as_deref().unwrap_or("the Windows folder")
            );
            if let Some(cd) = cd {
                args.splice(0..0, ["--cd".to_string(), cd]);
            }
            if let Some(own) = own {
                args.splice(0..0, ["-d".to_string(), own.to_string()]);
            }
            launch.program = Some((path.clone(), args));
            let shared = super::env::fresh()?.get("WSLENV").map(str::to_string);
            // The terminal's name crosses into the distribution too.
            let ours = "ELY_WSL/p:TERM_PROGRAM:TERM_PROGRAM_VERSION";
            let shared = shared.map_or(ours.into(), |list| format!("{list}:{ours}"));
            launch
                .env
                .push(("ELY_WSL".into(), dir.display().to_string()));
            launch.env.push(("WSLENV".into(), shared));
        }
        // Only cmd's own environment: there a batch's cd is cmd's.
        #[cfg(windows)]
        "cmd" => {
            // cmd refuses a share as its folder, saying so.
            if let Start::In(folder) = &start
                && unc(folder)
            {
                log::warn!(
                    "shell integration: cmd starts in Windows' folder, not {}",
                    folder.display()
                );
            }
            launch.program = Some((path.clone(), Vec::new()));
            let prompt = cmd::prompt(super::env::fresh()?.get("PROMPT"), true);
            launch.env.push(("PROMPT".into(), prompt));
        }
        _ => {
            launch.reports = false;
            // Windows has no login shell of its own, so the shell that was chosen runs as it is.
            #[cfg(windows)]
            {
                launch.program = Some((path.clone(), Vec::new()));
            }
            log::info!("shell integration: none for {path}; its folder goes unreported")
        }
    }
    log::info!("shell integration: {path} as {name}");
    Ok(launch)
}

#[cfg(unix)]
pub fn default_shell() -> anyhow::Result<String> {
    Ok(super::unix::login_shell_path()?)
}

/// `pwsh`, as Windows Terminal takes it, else the Windows PowerShell the system ships, else `cmd`.
#[cfg(windows)]
pub fn default_shell() -> anyhow::Result<String> {
    // The registry's PATH, so a shell in a folder added since this process opened is found.
    first_shell(&super::env::path()?)
}

/// The first of `pwsh`, `powershell` and `cmd` that `folders` hold, a program before an App Execution Alias.
#[cfg(windows)]
fn first_shell(folders: &str) -> anyhow::Result<String> {
    ["pwsh", "powershell", "cmd"]
        .into_iter()
        .find_map(|name| found(name, folders))
        .context("shell integration: neither pwsh, powershell nor cmd lies on PATH")
}

/// Program `name` in the first of `folders` that holds it as a program, else as an App Execution Alias.
#[cfg(windows)]
pub fn found(name: &str, folders: &str) -> Option<String> {
    let mut stub = None;
    for folder in env::split_paths(folders) {
        // One folder as a PATH of its own, so a `;` inside its name stays.
        let Ok(one) = env::join_paths([&folder]) else {
            continue;
        };
        if let Ok(found) = crate::settings::program_path_in(name, &one) {
            match crate::settings::alias(Path::new(&found)) {
                Ok(true) => {
                    log::info!("shell integration: {found} is an alias, taken if nothing else is");
                    stub.get_or_insert(found);
                }
                Ok(false) => return Some(found),
                Err(error) => log::error!("shell integration: {error:#}"),
            }
        }
    }
    // A Store install, PowerShell 7's among them, leaves only its alias.
    match &stub {
        Some(found) => log::info!("shell integration: {name} is {found}, an alias"),
        None => log::info!("shell integration: no {name} on PATH"),
    }
    stub
}

/// Whether `sh` is Git for Windows' `bin\sh.exe`, a bash launcher.
#[cfg(windows)]
fn git_bash(sh: &Path) -> bool {
    sh.parent()
        .filter(|bin| {
            bin.file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("bin"))
        })
        .and_then(Path::parent)
        .is_some_and(|root| root.join("usr").join("bin").join("bash.exe").is_file())
}

/// The integration folder and the `cygpath` beside `fish`, as that runtime names them.
#[cfg(windows)]
fn posix(fish: &Path, dir: &Path) -> anyhow::Result<(String, String)> {
    let cygpath = fish.with_file_name("cygpath.exe");
    anyhow::ensure!(
        cygpath.is_file(),
        "shell integration: no cygpath.exe beside {}, so fish's folders cannot be named",
        fish.display()
    );
    let mut command = std::process::Command::new(&cygpath);
    command.arg("-u").arg(dir).arg(&cygpath);
    std::os::windows::process::CommandExt::creation_flags(
        &mut command,
        crate::git::CREATE_NO_WINDOW,
    );
    let out = command
        .output()
        .with_context(|| format!("shell integration: {} did not run", cygpath.display()))?;
    anyhow::ensure!(
        out.status.success(),
        "shell integration: {} failed, {}: {}",
        cygpath.display(),
        out.status,
        String::from_utf8_lossy(&out.stderr).trim()
    );
    let text =
        String::from_utf8(out.stdout).context("shell integration: cygpath wrote no UTF-8")?;
    let [ours, cygpath] = text.lines().collect::<Vec<_>>()[..] else {
        anyhow::bail!("shell integration: cygpath named {text:?}, not two paths");
    };
    log::info!("shell integration: fish reads {ours}, and {cygpath} names its folders");
    Ok((ours.to_string(), cygpath.to_string()))
}

mod options;
#[cfg(unix)]
pub(super) use options::clicks;
#[cfg(unix)]
pub(super) use options::relays;
pub(super) use options::{options, starts};

#[cfg(all(test, unix))]
mod tests;

#[cfg(all(test, windows))]
mod windows_tests;
