//! The folder and the program the command line names for the first session.

use std::{ffi::OsString, path::PathBuf};

use anyhow::Context as _;

const USAGE: &str = "usage: elyterminal [FOLDER | --working-directory FOLDER | --working-directory=FOLDER | --startingDirectory FOLDER | --startingDirectory=FOLDER | -d FOLDER] [-T TITLE] [--noclose] [-e PROGRAM [ARG...]]";

/// xdg-terminal-exec's, Windows Terminal's and the short form.
const FOLDER_OPTIONS: [&str; 3] = ["--working-directory", "--startingDirectory", "-d"];

/// What the command line asks of the first session.
#[derive(Debug, PartialEq)]
pub struct Args {
    /// Bare or after a folder option.
    pub folder: Option<PathBuf>,
    /// Everything after `-e`, as written.
    pub command: Option<(String, Vec<String>)>,
    /// `-T`'s, the first session's name, as `x-terminal-emulator` passes a title.
    pub title: Option<String>,
    /// `--noclose`, as KIO passes Konsole's: the program's pane stays after it ends.
    pub hold: bool,
}

/// Whether COM started this copy, `-Embedding` alone, to take a console session Windows hands over.
#[cfg(windows)]
pub fn embedded(args: impl Iterator<Item = OsString>) -> bool {
    let args: Vec<_> = args.collect();
    args.len() == 1 && args[0].eq_ignore_ascii_case("-Embedding")
}

/// Reads `args`: a folder, bare or after an option, `-T`, `--noclose`, then `-e` and a program with its arguments.
pub fn parse(mut args: impl Iterator<Item = OsString>) -> anyhow::Result<Args> {
    let mut folder = None;
    let mut command = None;
    let mut title = None;
    let mut hold = false;
    while let Some(arg) = args.next() {
        if arg == "-T" {
            anyhow::ensure!(title.is_none(), "app: more than one -T; {USAGE}");
            let named = args
                .next()
                .with_context(|| format!("app: -T has no title; {USAGE}"))?;
            let named = named.into_string().map_err(|named| {
                anyhow::anyhow!("app: -T's {} is not UTF-8", named.to_string_lossy())
            })?;
            crate::settings::one_line("-T's title", &named)
                .map_err(|why| anyhow::anyhow!("app: {why}; {USAGE}"))?;
            // Trimmed as a rename trims a session's name; a blank one names nothing.
            let named = named.trim().to_string();
            anyhow::ensure!(!named.is_empty(), "app: -T's title is blank; {USAGE}");
            log::info!("app: the first session is named {named:?}, as asked");
            title = Some(named);
            continue;
        }
        if arg == "--noclose" {
            log::info!("app: --noclose, so the program's pane stays after it ends");
            hold = true;
            continue;
        }
        if arg == "-e" {
            let words = args
                .by_ref()
                .map(|word| {
                    word.into_string().map_err(|word| {
                        anyhow::anyhow!("app: -e's {} is not UTF-8", word.to_string_lossy())
                    })
                })
                .collect::<anyhow::Result<Vec<_>>>()?;
            let (program, rest) = words
                .split_first()
                .with_context(|| format!("app: -e names no program; {USAGE}"))?;
            log::info!("app: the first session runs {program} {rest:?}, as asked");
            command = Some((program.clone(), rest.to_vec()));
            break;
        }
        anyhow::ensure!(folder.is_none(), "app: more than one folder; {USAGE}");
        let arg = if let Some(value) = joined(&arg) {
            anyhow::ensure!(
                !value.is_empty(),
                "app: the folder option has no value; {USAGE}"
            );
            value
        } else if FOLDER_OPTIONS.iter().any(|option| arg == *option) {
            args.next()
                .with_context(|| format!("app: the folder option has no value; {USAGE}"))?
        } else {
            arg
        };
        folder = Some(named(arg)?);
    }
    Ok(Args {
        folder,
        command,
        title,
        hold,
    })
}

/// The folder of a long option and its value in one word, `--working-directory=FOLDER`, as a desktop's Open in Terminal passes it.
fn joined(arg: &OsString) -> Option<OsString> {
    let bytes = arg.as_encoded_bytes();
    FOLDER_OPTIONS
        .iter()
        .filter(|option| option.starts_with("--"))
        .find_map(|option| bytes.strip_prefix(option.as_bytes())?.strip_prefix(b"="))
        // SAFETY: split right after the ASCII `=`, so the rest is still a valid encoding.
        .map(|rest| unsafe { OsString::from_encoded_bytes_unchecked(rest.to_vec()) })
}

/// The folder `arg` names, as a full path.
fn named(arg: OsString) -> anyhow::Result<PathBuf> {
    let path = std::path::absolute(unquoted(arg, cfg!(windows)))
        .context("app: the folder argument makes no full path")?;
    anyhow::ensure!(
        path.is_dir(),
        "app: {} names no folder; {USAGE}",
        path.display()
    );
    log::info!(
        "app: the first session starts in {}, as asked",
        path.display()
    );
    Ok(path)
}

/// Explorer's `"C:\"` arrives as `C:"`; no name holds a quote.
fn unquoted(arg: OsString, windows: bool) -> PathBuf {
    match arg.to_str().and_then(|text| text.strip_suffix('"')) {
        Some(stem) if windows => format!("{stem}\\").into(),
        _ => arg.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> impl Iterator<Item = OsString> {
        list.iter()
            .map(OsString::from)
            .collect::<Vec<_>>()
            .into_iter()
    }

    fn folder(list: &[&str]) -> anyhow::Result<Option<PathBuf>> {
        parse(args(list)).map(|parsed| parsed.folder)
    }

    #[test]
    fn no_argument_names_no_folder_and_one_folder_names_itself() {
        assert_eq!(
            parse(args(&[])).expect("no argument"),
            Args {
                folder: None,
                command: None,
                title: None,
                hold: false
            }
        );
        let here = std::env::temp_dir();
        let named = folder(&[here.to_str().expect("text")]).expect("a folder");
        assert_eq!(
            named,
            Some(std::path::absolute(&here).expect("a full path"))
        );
        let current = folder(&["."]).expect("the current folder");
        assert_eq!(current, Some(std::env::current_dir().expect("a folder")));
    }

    #[test]
    fn linux_and_windows_directory_options_name_the_folder() {
        let here = std::env::temp_dir();
        let here = here.to_str().expect("text");
        for option in FOLDER_OPTIONS {
            let named = folder(&[option, here]).expect(option);
            assert_eq!(
                named,
                Some(std::path::absolute(here).expect("a full path")),
                "{option}"
            );
        }
    }

    #[test]
    fn a_long_option_and_its_folder_in_one_word_name_the_folder() {
        let here = std::env::temp_dir();
        let here = here.to_str().expect("text");
        for option in ["--working-directory", "--startingDirectory"] {
            let named = folder(&[&format!("{option}={here}")]).expect(option);
            assert_eq!(named, Some(std::path::absolute(here).expect("a full path")));
            let error = folder(&[&format!("{option}=")]).expect_err("no value");
            assert!(error.to_string().contains("no value"), "{error}");
        }
        // A folder named like an option alone, as `-d=x`, stays a folder.
        assert!(folder(&["-d=nowhere"]).is_err());
    }

    #[test]
    fn two_folders_or_a_file_are_refused() {
        let here = std::env::temp_dir();
        let here = here.to_str().expect("text");
        let error = folder(&[here, here]).expect_err("two");
        assert!(
            error.to_string().contains("more than one folder"),
            "{error}"
        );
        let file = std::env::current_exe().expect("this test");
        let error = folder(&[file.to_str().expect("text")]).expect_err("a file");
        assert!(error.to_string().contains("names no folder"), "{error}");

        let error = folder(&["-d"]).expect_err("no value");
        assert!(error.to_string().contains("has no value"), "{error}");
        let error = folder(&["-d", here, here]).expect_err("two folders");
        assert!(
            error.to_string().contains("more than one folder"),
            "{error}"
        );
    }

    #[test]
    fn e_takes_the_program_and_every_word_after_it() {
        let parsed = parse(args(&["-e", "nvim"])).expect("a program");
        assert_eq!(parsed.command, Some(("nvim".into(), Vec::new())));
        assert_eq!(parsed.folder, None);

        let here = std::env::temp_dir();
        let here = here.to_str().expect("text");
        let parsed =
            parse(args(&["--working-directory", here, "-e", "nvim", "a b"])).expect("both");
        assert_eq!(
            parsed.folder,
            Some(std::path::absolute(here).expect("a full path"))
        );
        assert_eq!(parsed.command, Some(("nvim".into(), vec!["a b".into()])));

        // The program's own -e and -d stay its own.
        let parsed = parse(args(&["-e", "sh", "-e", "-d", here])).expect("its own");
        assert_eq!(
            parsed.command,
            Some(("sh".into(), vec!["-e".into(), "-d".into(), here.into()]))
        );
    }

    #[test]
    fn t_names_the_first_session_as_x_terminal_emulator_passes_it() {
        let parsed = parse(args(&["-T", "Monitor", "-e", "top"])).expect("a title");
        assert_eq!(parsed.title.as_deref(), Some("Monitor"));
        assert_eq!(parsed.command, Some(("top".into(), Vec::new())));
        let parsed = parse(args(&["-e", "sh", "-T", "x"])).expect("its own");
        assert_eq!(parsed.title, None, "after -e, -T is the program's");
        assert!(parse(args(&["-T"])).is_err(), "no title");
        for blank in ["", " "] {
            assert!(parse(args(&["-T", blank])).is_err(), "{blank:?}");
        }
        for broken in ["a\nb", "a\rb", "\nMonitor\r"] {
            let error = parse(args(&["-T", broken])).expect_err(broken).to_string();
            assert!(error.contains("line break"), "{error}");
        }
        let parsed = parse(args(&["-T", " a "])).expect("a title");
        assert_eq!(
            parsed.title.as_deref(),
            Some("a"),
            "trimmed as a rename trims"
        );
        assert!(parse(args(&["-T", "a", "-T", "b"])).is_err(), "two titles");
    }

    #[test]
    fn noclose_before_e_holds_the_program_as_kio_passes_it() {
        let parsed = parse(args(&["--noclose", "-e", "sh", "-c", "x"])).expect("kio's words");
        assert!(parsed.hold);
        assert_eq!(
            parsed.command,
            Some(("sh".into(), vec!["-c".into(), "x".into()]))
        );
        let here = std::env::temp_dir();
        let here = here.to_str().expect("text");
        for words in [
            ["-d", here, "-T", "t", "--noclose"],
            ["--noclose", "-T", "t", "-d", here],
            ["-T", "t", "--noclose", "-d", here],
        ] {
            let mut words = words.to_vec();
            words.extend(["-e", "top"]);
            let parsed = parse(args(&words)).expect("mixed");
            assert!(parsed.hold, "{words:?}");
            assert_eq!(parsed.title.as_deref(), Some("t"));
            assert_eq!(
                parsed.folder,
                Some(std::path::absolute(here).expect("a full path"))
            );
            assert_eq!(parsed.command, Some(("top".into(), Vec::new())));
        }
        let parsed = parse(args(&["--noclose"])).expect("alone");
        assert!(parsed.hold);
        assert_eq!(parsed.command, None);
        let parsed = parse(args(&["--noclose", "--noclose", "-e", "top"])).expect("twice");
        assert!(parsed.hold, "twice reads as once");
        let parsed = parse(args(&["-e", "top", "--noclose"])).expect("its own");
        assert!(!parsed.hold, "after -e, --noclose is the program's");
        assert_eq!(
            parsed.command,
            Some(("top".into(), vec!["--noclose".into()]))
        );
    }

    #[test]
    fn any_words_after_e_come_back_unchanged_and_hold_only_with_noclose_before() {
        let alphabet = ["--noclose", "-e", "-T", "-d", "x", ""];
        let mut lists: Vec<Vec<&str>> = vec![Vec::new()];
        for _ in 0..4 {
            let longer: Vec<Vec<&str>> = lists
                .iter()
                .flat_map(|list| {
                    alphabet.iter().map(move |word| {
                        let mut list = list.clone();
                        list.push(word);
                        list
                    })
                })
                .collect();
            lists.extend(longer);
        }
        lists.sort();
        lists.dedup();
        for rest in &lists {
            for before in [&[][..], &["--noclose"][..], &["--noclose", "--noclose"][..]] {
                let mut words = before.to_vec();
                words.extend(["-e", "prog"]);
                words.extend(rest.iter().copied());
                let parsed = parse(args(&words)).expect("a program");
                assert_eq!(parsed.hold, !before.is_empty(), "{words:?}");
                let rest: Vec<String> = rest.iter().map(|word| word.to_string()).collect();
                assert_eq!(parsed.command, Some(("prog".into(), rest)), "{words:?}");
            }
        }
    }

    #[test]
    fn e_without_a_program_is_refused() {
        let error = parse(args(&["-e"])).expect_err("no program");
        assert!(error.to_string().contains("names no program"), "{error}");
        assert!(error.to_string().contains("-e PROGRAM"), "{error}");
    }

    #[cfg(windows)]
    #[test]
    fn com_s_embedding_alone_starts_a_copy_for_a_handoff() {
        assert!(embedded(args(&["-Embedding"])));
        assert!(embedded(args(&["-embedding"])));
        assert!(!embedded(args(&[])));
        assert!(!embedded(args(&["-Embedding", "C:\\"])));
    }

    #[test]
    fn explorer_s_quote_after_a_drive_s_backslash_reads_back_on_windows() {
        assert_eq!(unquoted(r#"C:""#.into(), true), PathBuf::from(r"C:\"));
        assert_eq!(unquoted(r"D:\proj".into(), true), PathBuf::from(r"D:\proj"));
        assert_eq!(unquoted(r#"odd""#.into(), false), PathBuf::from(r#"odd""#));
    }
}
