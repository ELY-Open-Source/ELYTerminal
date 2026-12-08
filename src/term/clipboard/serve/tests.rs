use super::busy;

/// Set in the child that runs the test on a window station of its own.
const STATION: &str = "ELYTERMINAL_TEST_CLIPBOARD_STATION";

/// Every program on the desktop shares its clipboard, so the test runs again in a child on a window station, and so a clipboard, no other program uses.
#[test]
fn a_clipboard_another_window_holds_is_busy() {
    if std::env::var_os(STATION).is_some() {
        return own_station();
    }
    let path = module_path!().split_once("::").expect("a crate path").1;
    let name = format!("{path}::a_clipboard_another_window_holds_is_busy");
    let exe = std::env::current_exe().expect("this test");
    let out = std::process::Command::new(exe)
        .args([&name, "--exact", "--test-threads=1"])
        .env(STATION, "1")
        .output()
        .expect("the child test starts");
    let (stdout, stderr) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(
        out.status.success() && stdout.contains("1 passed"),
        "the child test: {}\n{stdout}\n{stderr}",
        out.status
    );
}

/// winuser.h's flag that fails a station that already exists instead of opening it.
const CWF_CREATE_ONLY: u32 = 1;

fn own_station() {
    use std::ptr::null;
    use std::sync::mpsc::channel;
    use windows_sys::Win32::{
        Foundation::GENERIC_ALL,
        System::{
            DataExchange::{CloseClipboard, OpenClipboard},
            StationsAndDesktops::{
                CreateDesktopW, CreateWindowStationW, SetProcessWindowStation, SetThreadDesktop,
            },
        },
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE},
    };
    // An unnamed station is the logon session's, which every child shares; the pid makes it this child's.
    let name: Vec<u16> = format!("elyterminal-clipboard-test-{}\0", std::process::id())
        .encode_utf16()
        .collect();
    // SAFETY: a new window station, kept for this child's life.
    let station =
        unsafe { CreateWindowStationW(name.as_ptr(), CWF_CREATE_ONLY, GENERIC_ALL, null()) };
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
