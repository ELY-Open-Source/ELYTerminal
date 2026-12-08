use super::busy;

/// Set in the child that runs the test on a window station of its own.
const STATION: &str = "ELYTERMINAL_TEST_CLIPBOARD_STATION";

/// Every program on the desktop shares its clipboard, so the test runs again in a child on the logon session's unnamed window station; the lock orders only fixtures that take it, and another program on that station can still share the clipboard.
#[test]
fn a_clipboard_another_window_holds_is_busy() {
    use std::process::{Command, Stdio};
    if std::env::var_os(STATION).is_some() {
        return own_station();
    }
    let path = module_path!().split_once("::").expect("a crate path").1;
    let name = format!("{path}::a_clipboard_another_window_holds_is_busy");
    let exe = std::env::current_exe().expect("this test");
    let child = Command::new(exe)
        .args([&name, "--exact", "--test-threads=1", "--nocapture"])
        .env(STATION, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child test starts");
    let id = child.id();
    let (stuck, status, stdout, stderr) = reap(child, REAP_MS);
    assert!(
        !stuck,
        "the child test {id} did not finish within {REAP_MS} ms; killed; it had printed:\n{stdout}\n{stderr}"
    );
    assert!(
        status.success() && stdout.contains("1 passed"),
        "the child test {id}: {status}\n{stdout}\n{stderr}"
    );
    print!("{stdout}");
}

/// A child that prints more than a pipe holds and then fails comes back with all of it, not killed as stuck.
#[test]
fn a_child_printing_past_a_pipe_fails_with_all_it_printed() {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let child = Command::new("cmd.exe")
        .raw_arg("/d /c (for /l %i in (1,1,20000) do @echo line %i) & exit /b 3")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cmd starts");
    let (stuck, status, stdout, _) = reap(child, REAP_MS);
    assert!(!stuck, "a child that only wrote was killed as stuck");
    assert_eq!(status.code(), Some(3));
    assert_eq!(stdout.lines().count(), 20_000);
    assert_eq!(stdout.lines().last(), Some("line 20000"));
}

/// Waits up to `bound` ms for the child, killing it past that, and gives whether it was killed, its status and all it printed.
fn reap(
    mut child: std::process::Child,
    bound: u32,
) -> (bool, std::process::ExitStatus, String, String) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::{
        Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
        System::Threading::WaitForSingleObject,
    };
    // The pipes drain while the child runs, so a long panic cannot fill one and stall it.
    let stdout = read_all(child.stdout.take().expect("the child's stdout"));
    let stderr = read_all(child.stderr.take().expect("the child's stderr"));
    // SAFETY: the child's own process handle, alive until the child is reaped.
    let ended = unsafe { WaitForSingleObject(child.as_raw_handle(), bound) };
    let stuck = ended == WAIT_TIMEOUT;
    if stuck {
        child.kill().expect("the stuck child is killed");
    } else {
        assert_eq!(ended, WAIT_OBJECT_0, "{}", std::io::Error::last_os_error());
    }
    let status = child.wait().expect("the child is reaped");
    let stdout = stdout.join().expect("the child's stdout reader");
    let stderr = stderr.join().expect("the child's stderr reader");
    (stuck, status, stdout, stderr)
}

/// All of a pipe, read on a thread of its own until the child's end closes it.
fn read_all(mut pipe: impl std::io::Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.read_to_end(&mut bytes)
            .expect("the child test's pipe reads");
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// A hang guard only: about 70 times the longest wait, 422 ms, of 800 fixtures queued eight at once beside full suites.
const WAIT_MS: u32 = 30_000;

/// A hang guard only: the child's wait plus about 8 times the longest whole child run, 3.83 s, measured with it.
const REAP_MS: u32 = WAIT_MS + 30_000;

fn own_station() {
    use std::ptr::null;
    use std::sync::mpsc::channel;
    use windows_sys::Win32::{
        Foundation::{GENERIC_ALL, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
            },
            SECURITY_ATTRIBUTES,
        },
        Storage::FileSystem::SYNCHRONIZE,
        System::{
            DataExchange::{CloseClipboard, OpenClipboard},
            StationsAndDesktops::{
                CreateDesktopW, CreateWindowStationW, SetProcessWindowStation, SetThreadDesktop,
            },
            Threading::{CreateMutexExW, WaitForSingleObject},
        },
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE},
    };
    let everyone: Vec<u16> = "D:(A;;0x100000;;;WD)\0".encode_utf16().collect();
    let mut sd = std::ptr::null_mut();
    // SAFETY: a descriptor that lets any token, elevated or not, wait on the lock; kept for this child's life.
    let made = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            everyone.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            std::ptr::null_mut(),
        )
    };
    assert_ne!(made, 0, "{}", std::io::Error::last_os_error());
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };
    let lock: Vec<u16> = "Local\\elyterminal-clipboard-test\0"
        .encode_utf16()
        .collect();
    // SAFETY: the lock every child takes, never released: this child's exit abandons it.
    let mutex = unsafe { CreateMutexExW(&attributes, lock.as_ptr(), 0, SYNCHRONIZE) };
    assert!(!mutex.is_null(), "{}", std::io::Error::last_os_error());
    // The unnamed station is the logon session's, so another child waits here until this one exits.
    let started = std::time::Instant::now();
    match unsafe { WaitForSingleObject(mutex, WAIT_MS) } {
        WAIT_OBJECT_0 | WAIT_ABANDONED => {}
        WAIT_TIMEOUT => panic!(
            "the lock Local\\elyterminal-clipboard-test: a live holder did not let go within {WAIT_MS} ms"
        ),
        _ => panic!("{}", std::io::Error::last_os_error()),
    }
    println!("the lock took {} ms", started.elapsed().as_millis());
    // SAFETY: a new unnamed window station, kept for this child's life.
    let station = unsafe { CreateWindowStationW(null(), 0, GENERIC_ALL, null()) };
    assert!(!station.is_null(), "{}", std::io::Error::last_os_error());
    assert_ne!(
        unsafe { SetProcessWindowStation(station) },
        0,
        "{}",
        std::io::Error::last_os_error()
    );
    let desk: Vec<u16> = "clipboard\0".encode_utf16().collect();
    // SAFETY: a desktop on that station, kept for this child's life.
    let desktop = unsafe { CreateDesktopW(desk.as_ptr(), null(), null(), 0, GENERIC_ALL, null()) };
    assert!(!desktop.is_null(), "{}", std::io::Error::last_os_error());
    assert_ne!(
        unsafe { SetThreadDesktop(desktop) },
        0,
        "{}",
        std::io::Error::last_os_error()
    );
    let desktop = desktop as usize;
    let (held, hold) = (channel(), channel::<()>());
    // Another program holds it with a window of its own.
    let holder = std::thread::spawn(move || {
        assert_ne!(
            unsafe { SetThreadDesktop(desktop as _) },
            0,
            "{}",
            std::io::Error::last_os_error()
        );
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: a message-only window, destroyed below.
        let window = unsafe {
            let none = std::ptr::null_mut();
            let (name, style) = (class.as_ptr(), 0);
            CreateWindowExW(
                0,
                name,
                name,
                style,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                none,
                none,
                none,
            )
        };
        assert!(!window.is_null());
        assert_ne!(unsafe { OpenClipboard(window) }, 0);
        held.0.send(()).unwrap();
        hold.1.recv().unwrap();
        unsafe {
            CloseClipboard();
            DestroyWindow(window);
        }
    });
    held.1.recv().unwrap();
    assert!(busy());
    hold.0.send(()).unwrap();
    holder.join().unwrap();
    assert!(!busy());
}
