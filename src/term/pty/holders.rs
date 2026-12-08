//! Who holds a file, by Windows' Restart Manager, so a test whose write fails for a file in use names the process.

use std::{
    os::windows::ffi::{OsStrExt as _, OsStringExt as _},
    path::{Path, PathBuf},
};

use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_MORE_DATA, ERROR_SUCCESS},
    System::{
        RestartManager::{
            CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
            RmStartSession,
        },
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
    },
};

/// A process that holds a file.
pub struct Holder {
    id: u32,
    name: String,
    image: Result<PathBuf, String>,
}

impl std::fmt::Display for Holder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.image {
            Ok(image) => write!(f, "{} (pid {}, {})", self.name, self.id, image.display()),
            Err(why) => write!(f, "{} (pid {}, {why})", self.name, self.id),
        }
    }
}

/// The processes holding `file`, any path.
pub fn holders(file: &Path) -> Result<Vec<Holder>, String> {
    let mut session = 0;
    let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    // SAFETY: the key has room for the session key and its end.
    let started = unsafe { RmStartSession(&mut session, 0, key.as_mut_ptr()) };
    if started != ERROR_SUCCESS {
        return Err(format!(
            "the Restart Manager did not start: error {started}"
        ));
    }
    let listed = list(session, file);
    // SAFETY: the session was started above.
    let ended = unsafe { RmEndSession(session) };
    if ended != ERROR_SUCCESS {
        return Err(format!("the Restart Manager did not end: error {ended}"));
    }
    listed
}

fn list(session: u32, file: &Path) -> Result<Vec<Holder>, String> {
    let wide: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    let names = [wide.as_ptr()];
    // SAFETY: one name, ended by a zero, that outlives the call.
    let registered = unsafe {
        RmRegisterResources(
            session,
            1,
            names.as_ptr(),
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
        )
    };
    if registered != ERROR_SUCCESS {
        return Err(format!(
            "{} not registered: error {registered}",
            file.display()
        ));
    }
    let mut infos: Vec<RM_PROCESS_INFO> = Vec::new();
    loop {
        let (mut needed, mut count, mut reasons) = (0, infos.capacity() as u32, 0);
        // SAFETY: `count` is the room the list has.
        let got = unsafe {
            RmGetList(
                session,
                &mut needed,
                &mut count,
                infos.as_mut_ptr(),
                &mut reasons,
            )
        };
        match got {
            ERROR_SUCCESS => {
                // SAFETY: the call wrote `count` entries.
                unsafe { infos.set_len(count as usize) };
                return Ok(infos.iter().map(holder).collect());
            }
            ERROR_MORE_DATA => infos.reserve_exact(needed as usize),
            error => {
                return Err(format!(
                    "the holders of {} not listed: error {error}",
                    file.display()
                ));
            }
        }
    }
}

fn holder(info: &RM_PROCESS_INFO) -> Holder {
    let id = info.Process.dwProcessId;
    let end = info
        .strAppName
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(info.strAppName.len());
    Holder {
        id,
        name: String::from_utf16_lossy(&info.strAppName[..end]),
        image: image(id),
    }
}

fn image(id: u32) -> Result<PathBuf, String> {
    // SAFETY: a plain call; the handle is closed below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id) };
    if process.is_null() {
        return Err(format!(
            "its image unread: {}",
            std::io::Error::last_os_error()
        ));
    }
    let mut path = [0u16; 1024];
    let mut size = path.len() as u32;
    // SAFETY: `size` is the buffer's room.
    let read = unsafe { QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut size) };
    let image = if read == 0 {
        Err(format!(
            "its image unread: {}",
            std::io::Error::last_os_error()
        ))
    } else {
        Ok(PathBuf::from(std::ffi::OsString::from_wide(
            &path[..size as usize],
        )))
    };
    // SAFETY: the handle was opened above.
    unsafe { CloseHandle(process) };
    image
}

/// A folder under the worktree's `target` and the host it runs; both end on every path, a panic included.
struct Fixture {
    folder: PathBuf,
    host: Option<std::process::Child>,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder for the host");
        Self { folder, host: None }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let mut failed = Vec::new();
        if let Some(mut host) = self.host.take() {
            let id = host.id();
            // Only a killed host is waited on, so the wait cannot hang on a living one.
            match host.kill() {
                Ok(()) => {
                    if let Err(e) = host.wait() {
                        failed.push(format!("the host {id} not reaped: {e}"));
                    }
                }
                Err(e) => match host.try_wait() {
                    Ok(Some(_)) => {}
                    Ok(None) => {
                        failed.push(format!(
                            "the host {id} not killed: {e}; the host {id} is left running"
                        ));
                    }
                    Err(read) => failed.push(format!(
                        "the host {id} not killed: {e}, nor read: {read}; the host {id} is left running"
                    )),
                },
            }
        }
        if let Err(e) = std::fs::remove_dir_all(&self.folder) {
            failed.push(format!("{} not removed: {e}", self.folder.display()));
        }
        if failed.is_empty() {
            return;
        }
        let failed = format!("pty: the held-host fixture: {}", failed.join("; "));
        if std::thread::panicking() {
            log::error!("{failed}");
        } else {
            panic!("{failed}");
        }
    }
}

#[test]
fn a_host_an_earlier_run_left_running_keeps_its_image_and_is_named() {
    use std::os::windows::process::CommandExt as _;
    crate::testlog::init();
    let from = Path::new(env!("ELY_CONPTY"));
    let mut fixture = Fixture::new("held-host");
    super::place(from, &fixture.folder).expect("ConPTY in an empty folder");
    let host = fixture.folder.join("OpenConsole.exe");
    let held = std::process::Command::new(&host)
        .args(["--headless", "--", "cmd.exe", "/k"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
        .spawn()
        .expect("the host runs");
    let id = held.id();
    fixture.host = Some(held);
    let named = crate::term::holders::holders(&host).expect("the host's holders");
    let listed = named
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    eprintln!("{} held by: {listed}", host.display());
    assert!(named.iter().any(|holder| holder.id == id), "{listed}");
    let refused = std::fs::copy(from.join("OpenConsole.exe"), &host).map_err(|e| e.raw_os_error());
    assert_eq!(
        refused.err(),
        Some(Some(32)),
        "a running host's image was overwritten"
    );
    super::place(from, &fixture.folder).expect("ConPTY placed beside a running host");
}
