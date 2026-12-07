//! The `data` folder beside the binary, which verify never lets the app take, and the app's own word on what it took.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Fails naming the `data` folder the app at `bin` would keep its settings in, beside its real file or its `.app` bundle.
/// Checked before the start, once the door answers and before cleaning; one that comes and goes between checks is unseen here, and `clean_start` reads the app's own choice.
pub fn refuse_data(bin: &Path) -> Result<(), String> {
    let real = fs::canonicalize(bin)
        .map_err(|error| format!("could not resolve {}: {error}", bin.display()))?;
    let mut folder = real
        .parent()
        .ok_or_else(|| format!("{} lies in no folder", real.display()))?;
    if folder.ends_with(Path::new("Contents").join("MacOS"))
        && let Some(bundle) = folder.parent().and_then(Path::parent)
        && bundle
            .extension()
            .is_some_and(|extension| extension == "app")
        && let Some(beside) = bundle.parent()
    {
        folder = beside;
    }
    let data = folder.join("data");
    match fs::metadata(&data) {
        Ok(_) => Err(format!(
            "{} lies beside {}, and the app would keep its settings there; the real run does not start",
            data.display(),
            bin.display()
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("could not read {}: {error}", data.display())),
    }
}

/// Fails unless the app's log says it took no `data` folder, the line it writes as it loads its settings.
pub fn clean_start(log: &str) -> Result<(), String> {
    if log.contains("settings: no data folder beside the executable") {
        return Ok(());
    }
    match log
        .lines()
        .find(|line| line.contains("settings: keeping data in"))
    {
        Some(line) => Err(format!("the app took a data folder: {line}")),
        None => Err(format!(
            "the app's log names no data folder choice:
{log}"
        )),
    }
}

/// Copies `bin`'s real file, and the ConPTY files beside it where they lie, into the new `folder`.
pub fn copy_in(bin: &Path, folder: &Path) -> Result<PathBuf, String> {
    let real = fs::canonicalize(bin)
        .map_err(|error| format!("could not resolve {}: {error}", bin.display()))?;
    let (Some(from), Some(name)) = (real.parent(), real.file_name()) else {
        return Err(format!("{} names no file in a folder", real.display()));
    };
    fs::create_dir(folder)
        .map_err(|error| format!("could not make {}: {error}", folder.display()))?;
    let copy = folder.join(name);
    fs::copy(&real, &copy).map_err(|error| {
        format!(
            "could not copy {} to {}: {error}",
            real.display(),
            copy.display()
        )
    })?;
    for file in ["conpty.dll", "OpenConsole.exe", "OpenConsoleProxy.dll"] {
        let at = from.join(file);
        match fs::copy(&at, folder.join(file)) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!("could not copy {}: {error}", at.display()));
            }
        }
    }
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path, process};

    use super::{clean_start, copy_in, refuse_data};
    use crate::run::now;

    #[test]
    fn a_start_that_took_a_data_folder_is_not_a_clean_one() {
        let clean = "[INFO elyterminal::settings::store] settings: no data folder beside the executable; settings in a, shell integration in b
";
        assert_eq!(clean_start(clean), Ok(()));
        let portable = "[INFO elyterminal::settings::store] settings: keeping data in /x/data beside the executable
";
        let error = clean_start(portable).expect_err("a portable start");
        assert!(error.contains("/x/data"), "{error}");
        assert!(clean_start("").is_err(), "a log that names no choice");
    }

    #[test]
    fn a_binary_with_a_data_folder_beside_it_or_its_bundle_is_refused_by_name() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("target")
            .join(format!(
                "verify-data.test-{}-{}",
                process::id(),
                now().as_nanos()
            ));
        let bundle = folder
            .join("ELYTerminal.app")
            .join("Contents")
            .join("MacOS");
        fs::create_dir_all(&bundle).expect("a folder");
        let loose = folder.join("elyterminal");
        let inside = bundle.join("elyterminal");
        for bin in [&loose, &inside] {
            fs::write(bin, "").expect("a binary");
            assert_eq!(refuse_data(bin), Ok(()));
        }
        fs::create_dir(folder.join("data")).expect("a data folder");
        for bin in [&loose, &inside] {
            let error = refuse_data(bin).expect_err("the data folder is the user's");
            assert!(error.contains("data"), "{error}");
            assert!(error.contains("verify-data.test-"), "{error}");
        }
        fs::remove_dir_all(&folder).expect("cleanup");
    }

    #[test]
    fn the_app_runs_from_verify_s_folder_so_a_data_folder_beside_the_given_binary_is_never_its() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("target")
            .join(format!(
                "verify-copy.test-{}-{}",
                process::id(),
                now().as_nanos()
            ));
        let given = folder.join("given");
        fs::create_dir_all(&given).expect("a folder");
        let bin = given.join("elyterminal");
        fs::write(&bin, "the app").expect("a binary");
        fs::write(given.join("conpty.dll"), "conpty").expect("a ConPTY file");
        let home = folder.join("home");
        fs::create_dir(&home).expect("verify's folder");
        let copy = copy_in(&bin, &home.join("bin")).expect("copied");
        assert!(copy.starts_with(&home), "{}", copy.display());
        assert_eq!(fs::read_to_string(&copy).expect("the copy"), "the app");
        let conpty = copy.with_file_name("conpty.dll");
        assert_eq!(
            fs::read_to_string(conpty).expect("ConPTY beside it"),
            "conpty"
        );
        fs::create_dir(given.join("data")).expect("a data folder after the first check");
        assert_eq!(
            refuse_data(&copy),
            Ok(()),
            "the copy has no data folder beside it"
        );
        fs::remove_dir_all(&folder).expect("cleanup");
    }
}
