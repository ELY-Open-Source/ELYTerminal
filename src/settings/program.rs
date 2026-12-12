//! The program a shell setting names, as a session starts it.

use std::{
    env,
    ffi::OsStr,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Component, Path, PathBuf},
};

use anyhow::Context as _;

/// The program `shell` names, as a session starts it: a file at a full path, or the first in `PATH`'s full folders.
pub fn program_path(shell: &str) -> anyhow::Result<String> {
    program_path_in(shell, &env::var_os("PATH").unwrap_or_default())
}

/// The program `shell` names, in `folders` as `PATH` lists them.
pub fn program_path_in(shell: &str, folders: &impl AsRef<OsStr>) -> anyhow::Result<String> {
    find(shell, folders.as_ref(), cfg!(windows))
}

/// Whether `shell` can name a program at all: a full path, or a bare name `PATH` may hold.
pub(super) fn form(shell: &str) -> anyhow::Result<()> {
    let path = Path::new(shell);
    let bare = matches!(
        path.components().collect::<Vec<_>>()[..],
        [Component::Normal(name)] if name == OsStr::new(shell)
    );
    anyhow::ensure!(
        path.is_absolute() || bare,
        "shell is {shell:?}, neither a full path nor a bare name"
    );
    Ok(())
}

/// Why `shell` names no program, where it names none in `PATH`.
pub fn gone(shell: &str) -> Option<anyhow::Error> {
    let folders = env::var_os("PATH").unwrap_or_default();
    locate(shell, &folders, cfg!(windows))
        .is_none()
        .then(|| names_none(shell))
}

/// `shell` naming no program.
fn names_none(shell: &str) -> anyhow::Error {
    anyhow::anyhow!("shell is {shell:?}, which names no program")
}

/// `shell`'s program, or the first one named so in `folders`, listed as `PATH` lists them; with `exe`, as on Windows, a name without an extension means name.exe.
pub(super) fn find(shell: &str, folders: &OsStr, exe: bool) -> anyhow::Result<String> {
    let found = locate(shell, folders, exe).ok_or_else(|| names_none(shell))?;
    let text = found.to_str().with_context(|| {
        format!(
            "shell is {shell:?}, found at {}, which is not UTF-8",
            found.display()
        )
    })?;
    Ok(text.to_string())
}

/// The file `find` takes for `shell`, if any.
fn locate(shell: &str, folders: &OsStr, exe: bool) -> Option<PathBuf> {
    let path = Path::new(shell);
    // A relative path, or a relative folder, would hang on each session's own folder.
    if path.is_absolute() {
        program(path).then(|| path.to_path_buf())
    } else if path.components().count() == 1 {
        let name = if exe && !shell.contains('.') {
            format!("{shell}.exe")
        } else {
            shell.to_string()
        };
        env::split_paths(folders)
            .filter(|folder| folder.is_absolute())
            .map(|folder| folder.join(&name))
            .find(|file| program(file))
    } else {
        None
    }
}

/// On Windows, refuses a program that opens a window of its own, naming Git's `bin\bash.exe` beside it.
pub fn console(program: &str) -> anyhow::Result<()> {
    if !cfg!(windows) {
        return Ok(());
    }
    let path = Path::new(program);
    #[cfg(windows)]
    if alias(path)? {
        log::info!("settings: {program} is an App Execution Alias, so its header goes unread");
        return Ok(());
    }
    let subsystem = subsystem(path).with_context(|| format!("{program} does not read"))?;
    if subsystem != Some(WINDOWS_GUI) {
        return Ok(());
    }
    let bash = path.with_file_name("bin").join("bash.exe");
    if bash.is_file() {
        anyhow::bail!(
            "{program} opens a window of its own; Git's shell for a terminal is {}",
            bash.display()
        );
    }
    anyhow::bail!("{program} opens a window of its own, not a console")
}

/// Whether `path` is an App Execution Alias, a reparse point `CreateProcess` starts and no program opens.
#[cfg(windows)]
pub fn alias(path: &Path) -> anyhow::Result<bool> {
    use std::os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TAG_INFO, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FileAttributeTagInfo, GetFileInformationByHandleEx,
    };
    /// `IO_REPARSE_TAG_APPEXECLINK`.
    const APPEXECLINK: u32 = 0x8000_001B;
    let attributes = std::fs::symlink_metadata(path)
        .with_context(|| format!("{} gives no attributes", path.display()))?
        .file_attributes();
    // A file without the reparse bit is a program, asked nothing more, as in 0.2.7.
    if attributes & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
        return Ok(false);
    }
    let file = std::fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .with_context(|| format!("{} does not open as a reparse point", path.display()))?;
    let mut info = FILE_ATTRIBUTE_TAG_INFO {
        FileAttributes: 0,
        ReparseTag: 0,
    };
    // SAFETY: `info` is the struct `FileAttributeTagInfo` names, sized as passed.
    let read = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileAttributeTagInfo,
            (&raw mut info).cast(),
            size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
        )
    };
    if read == 0 {
        return Err(std::io::Error::last_os_error())
            .with_context(|| format!("{} gives no reparse tag", path.display()));
    }
    Ok(info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 && info.ReparseTag == APPEXECLINK)
}

/// PE's subsystem of a program with a window of its own.
const WINDOWS_GUI: u16 = 2;

/// The subsystem a PE file's optional header names; none for a file that is no PE program, a script among them.
fn subsystem(path: &Path) -> anyhow::Result<Option<u16>> {
    let mut file = File::open(path)?;
    let mut word = [0; 4];
    if file.read(&mut word[..2])? < 2 || word[..2] != *b"MZ" {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(0x3c))?;
    file.read_exact(&mut word)?;
    let header = u64::from(u32::from_le_bytes(word));
    file.seek(SeekFrom::Start(header))?;
    file.read_exact(&mut word)?;
    anyhow::ensure!(word == *b"PE\0\0", "no PE header at {header}");
    let mut half = [0; 2];
    file.seek(SeekFrom::Start(header + 24 + 68))?;
    file.read_exact(&mut half)?;
    Ok(Some(u16::from_le_bytes(half)))
}

/// Whether `path` is a file the running user may run, as the system answers, ACLs too.
#[cfg(unix)]
pub(super) fn program(path: &Path) -> bool {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let Ok(name) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    path.is_file() && unsafe { libc::access(name.as_ptr(), libc::X_OK) } == 0
}

#[cfg(not(unix))]
pub(super) fn program(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::{WINDOWS_GUI, console, subsystem};

    /// A file of a PE header at 0x80 naming `kind` as its subsystem.
    fn pe(path: &std::path::Path, kind: u16) {
        let mut bytes = vec![0; 0x80 + 24 + 70];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3c] = 0x80;
        bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
        bytes[0x80 + 24 + 68..][..2].copy_from_slice(&kind.to_le_bytes());
        std::fs::write(path, bytes).expect("written");
    }

    #[test]
    fn a_program_s_subsystem_reads_from_its_pe_header() {
        let folder = std::env::temp_dir().join(format!("ely-pe-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("bin")).expect("a folder");
        let (gui, cli) = (
            folder.join("git-bash.exe"),
            folder.join("bin").join("bash.exe"),
        );
        pe(&gui, WINDOWS_GUI);
        pe(&cli, 3);
        assert_eq!(subsystem(&gui).expect("reads"), Some(WINDOWS_GUI));
        assert_eq!(subsystem(&cli).expect("reads"), Some(3));
        let script = folder.join("start.cmd");
        std::fs::write(&script, "@echo off\r\n").expect("written");
        assert_eq!(subsystem(&script).expect("reads"), None, "no PE program");
        console(script.to_str().expect("UTF-8")).expect("a script passes");
        std::fs::write(&script, "MZ").expect("written");
        assert!(subsystem(&script).is_err(), "a PE file cut short");
        // A folder's name makes no alias, so its window is still refused.
        let named = folder.join("WindowsApps").join("pwsh.exe");
        std::fs::create_dir_all(folder.join("WindowsApps")).expect("a folder");
        pe(&named, WINDOWS_GUI);
        let named = console(named.to_str().expect("UTF-8"));
        assert_eq!(named.is_err(), cfg!(windows), "{named:?}");
        let refused = console(gui.to_str().expect("UTF-8"));
        if cfg!(windows) {
            let error = refused.expect_err("a window of its own").to_string();
            assert!(error.contains(&cli.display().to_string()), "{error}");
            console(cli.to_str().expect("UTF-8")).expect("a console program");
        } else {
            refused.expect("only Windows asks");
        }
        std::fs::remove_dir_all(&folder).expect("cleaned");
    }
}
