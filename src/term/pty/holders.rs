//! Who holds a file, by Windows' Restart Manager, so a copy that fails for a file in use names the process.

use std::{
    os::windows::ffi::{OsStrExt as _, OsStringExt as _},
    path::{Path, PathBuf},
    time::Duration,
};

use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_INVALID_PARAMETER, ERROR_MORE_DATA, ERROR_SUCCESS, WAIT_OBJECT_0,
        WAIT_TIMEOUT,
    },
    System::{
        RestartManager::{
            CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
            RmStartSession,
        },
        Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            QueryFullProcessImageNameW, WaitForSingleObject,
        },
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

/// The processes holding `file`.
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

/// Waits, up to `bound` each, until every process running `image` itself has ended, so the file can be written.
pub fn ended(image: &Path, bound: Duration) -> Result<(), String> {
    let wanted = image
        .canonicalize()
        .map_err(|e| format!("{} unread: {e}", image.display()))?;
    for holder in holders(image)? {
        let runs = holder
            .image
            .as_ref()
            .is_ok_and(|held| held.canonicalize().is_ok_and(|held| held == wanted));
        if !runs {
            continue;
        }
        log::info!(
            "pty: waiting for {holder} to end before {} is copied",
            image.display()
        );
        // SAFETY: a plain call; the handle is closed below.
        let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, holder.id) };
        if process.is_null() {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) {
                log::info!("pty: {holder} ended before it was waited on");
                continue;
            }
            return Err(format!("{holder} not opened to wait on: {error}"));
        }
        // SAFETY: the handle is open with the right to wait on it.
        let waited = unsafe { WaitForSingleObject(process, bound.as_millis() as u32) };
        let error = std::io::Error::last_os_error();
        // SAFETY: the handle was opened above.
        unsafe { CloseHandle(process) };
        match waited {
            WAIT_OBJECT_0 => log::info!("pty: {holder} ended"),
            WAIT_TIMEOUT => {
                return Err(format!(
                    "{holder} still runs {} after {bound:?}",
                    image.display()
                ));
            }
            _ => return Err(format!("{holder} not waited on: {error}")),
        }
    }
    Ok(())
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
