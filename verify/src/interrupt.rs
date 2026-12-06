//! An interrupt or hangup only marks verify as stopped; the stage running ends and the real run cleans up.

use std::sync::atomic::{AtomicBool, Ordering};

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// Fails once an interrupt came.
pub fn check() -> Result<(), String> {
    if INTERRUPTED.load(Ordering::SeqCst) {
        return Err("interrupted".into());
    }
    Ok(())
}

#[cfg(unix)]
pub fn install() -> Result<(), String> {
    extern "C" fn on_signal(_: libc::c_int) {
        INTERRUPTED.store(true, Ordering::SeqCst);
    }
    for signal in [libc::SIGHUP, libc::SIGINT, libc::SIGTERM] {
        let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        // SAFETY: the handler only stores to an atomic.
        if unsafe { libc::signal(signal, handler) } == libc::SIG_ERR {
            return Err(format!(
                "could not take signal {signal}: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    Ok(())
}

#[cfg(windows)]
pub fn install() -> Result<(), String> {
    use windows_sys::{Win32::Foundation::TRUE, Win32::System::Console::SetConsoleCtrlHandler};

    unsafe extern "system" fn on_control(_: u32) -> windows_sys::core::BOOL {
        INTERRUPTED.store(true, Ordering::SeqCst);
        TRUE
    }
    // SAFETY: the handler only stores to an atomic.
    if unsafe { SetConsoleCtrlHandler(Some(on_control), TRUE) } == 0 {
        return Err(format!(
            "could not take Ctrl+C: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}
