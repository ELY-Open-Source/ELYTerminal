//! Who holds a file, by Windows' Restart Manager, so a copy that fails for a file in use names the process.

use std::{os::windows::ffi::OsStrExt as _, path::Path};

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

/// The processes holding `file`, each as its id, name and image path.
pub fn holders(file: &Path) -> Result<Vec<String>, String> {
    let mut session = 0;
    let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    let started = unsafe { RmStartSession(&mut session, 0, key.as_mut_ptr()) };
    if started != ERROR_SUCCESS {
        return Err(format!(
            "the Restart Manager did not start: error {started}"
        ));
    }
    let listed = list(session, file);
    let ended = unsafe { RmEndSession(session) };
    if ended != ERROR_SUCCESS {
        return Err(format!("the Restart Manager did not end: error {ended}"));
    }
    listed
}

fn list(session: u32, file: &Path) -> Result<Vec<String>, String> {
    let wide: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    let names = [wide.as_ptr()];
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
                unsafe { infos.set_len(count as usize) };
                return Ok(infos.iter().map(described).collect());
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

fn described(info: &RM_PROCESS_INFO) -> String {
    let id = info.Process.dwProcessId;
    let end = info
        .strAppName
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(256);
    let name = String::from_utf16_lossy(&info.strAppName[..end]);
    format!("{name} (pid {id}, {})", image(id))
}

fn image(id: u32) -> String {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id) };
    if process.is_null() {
        return format!("its image unread: {}", std::io::Error::last_os_error());
    }
    let mut path = [0u16; 1024];
    let mut size = path.len() as u32;
    let read = unsafe { QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut size) };
    let text = if read == 0 {
        format!("its image unread: {}", std::io::Error::last_os_error())
    } else {
        String::from_utf16_lossy(&path[..size as usize])
    };
    unsafe { CloseHandle(process) };
    text
}
