use std::{env, ffi::OsStr};

use super::{KEYS, *};

#[test]
fn a_shell_names_a_program_or_none() {
    let shell = |shell: &str| Settings {
        shell: shell.into(),
        ..Settings::default()
    };
    assert!(shell("").validate(KEYS).is_ok(), "the login shell");
    let named = if cfg!(windows) { "cmd" } else { "sh" };
    assert!(shell(named).validate(KEYS).is_ok(), "a name on PATH");
    let error = shell("/no/such/shell").validate(KEYS).expect_err("no file");
    let said = "shell is \"/no/such/shell\", which names no program";
    assert_eq!(error.to_string(), said);
    assert!(shell("bin/sh").validate(KEYS).is_err(), "a relative path");
    #[cfg(unix)]
    {
        let sh = find("sh", OsStr::new("/bin"), false).expect("sh");
        assert_eq!(sh, "/bin/sh");
        let root = OsStr::new("/");
        assert!(
            find("bin/sh", root, false).is_err(),
            "a relative path, though / holds bin/sh"
        );
        assert!(shell("/bin/sh").validate(KEYS).is_ok());
        assert!(shell("/bin").validate(KEYS).is_err(), "a folder");
        // A file of its own, since a machine's /etc/hosts may carry an execute bit.
        let plain = std::env::temp_dir().join(format!("ely-plain-{}", std::process::id()));
        std::fs::write(&plain, "text").expect("a plain file");
        let refused = shell(plain.to_str().expect("UTF-8"))
            .validate(KEYS)
            .is_err();
        std::fs::remove_file(&plain).expect("the file goes");
        assert!(refused, "a file that does not run");
    }
}

#[cfg(unix)]
#[test]
fn a_shell_runs_for_this_user_from_a_full_folder() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let folder = std::env::temp_dir().join(format!("elyterminal-shell-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a test folder");
    let file = folder.join("review-shell");
    fs::write(&file, "#!/bin/sh\n").expect("a script");
    // Root may run what any execute bit allows.
    let root = unsafe { libc::geteuid() } == 0;
    for (mode, runs) in [(0o644, false), (0o641, root), (0o755, true)] {
        fs::set_permissions(&file, fs::Permissions::from_mode(mode)).expect("a mode");
        assert_eq!(program(&file), runs, "mode {mode:o}");
    }
    let found = find("review-shell", folder.as_os_str(), false).expect("a program");
    assert_eq!(Path::new(&found), file);
}

#[test]
fn exe_joins_only_a_name_without_an_extension() {
    use std::fs;
    let folder = env::temp_dir().join(format!("elyterminal-exe-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a test folder");
    let file = folder.join("review.exe");
    fs::write(&file, "").expect("a program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("755");
    }
    let folders = folder.as_os_str();
    for name in ["review", "review.exe"] {
        let found = find(name, folders, true).expect("review.exe");
        assert_eq!(Path::new(&found), file, "{name}");
    }
    assert!(
        find("review.com", folders, true).is_err(),
        "its own extension"
    );
    assert!(
        find("review", folders, false).is_err(),
        "no .exe off Windows"
    );
    fs::remove_dir_all(&folder).expect("cleanup");
}

#[cfg(target_os = "linux")]
#[test]
fn a_program_at_a_path_not_in_utf_8_counts_for_none() {
    use std::{
        ffi::OsString,
        fs,
        os::unix::{ffi::OsStringExt, fs::PermissionsExt},
        path::PathBuf,
    };
    let folder = env::temp_dir().join(format!("elyterminal-bytes-{}-", std::process::id()));
    let mut name = folder.into_os_string().into_vec();
    name.push(0xff);
    let folder = PathBuf::from(OsString::from_vec(name));
    fs::create_dir_all(&folder).expect("a folder named in raw bytes");
    let file = folder.join("review-shell");
    fs::write(&file, "#!/bin/sh\n").expect("a script");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("755");
    assert!(program(&file), "the file runs");
    let error = find("review-shell", folder.as_os_str(), false).expect_err("not UTF-8");
    assert!(error.to_string().ends_with("which is not UTF-8"), "{error}");
    fs::remove_dir_all(&folder).expect("cleanup");
}

#[test]
fn a_relative_folder_counts_for_none() {
    // Tests run in the crate, whose scripts folder holds a program.
    let scripts = OsStr::new("scripts");
    assert!(program(Path::new("scripts/check.sh")));
    assert!(find("check.sh", scripts, false).is_err());
}
