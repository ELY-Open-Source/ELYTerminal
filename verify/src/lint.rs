//! What no lint holds over every listed text file: 1000 lines, credentials by these patterns; in Rust, multi-line comments, doc comments excepted.

use std::{ffi::OsStr, fs, path::Path, process::Command};

use regex::bytes::Regex;

/// Every file `git ls-files -co --exclude-standard` lists: tracked, or untracked and not ignored.
pub fn check() -> Result<(), String> {
    let credential = Regex::new(
        r#"gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|AKIA[0-9A-Z]{16}|xox[abprs]-[A-Za-z0-9-]{10,}|sk-[A-Za-z0-9]{32,}"#,
    )
    .expect("a valid pattern");
    let comments = Comments::new();
    let listed = Command::new("git")
        .args(["ls-files", "-z", "-co", "--exclude-standard"])
        .output()
        .map_err(|error| format!("could not start `git ls-files`: {error}"))?;
    if !listed.status.success() {
        return Err(format!(
            "`git ls-files -z -co --exclude-standard` exited with {}: {}",
            listed.status,
            String::from_utf8_lossy(&listed.stderr).trim_end()
        ));
    }
    let mut failures = Vec::new();
    for name in listed
        .stdout
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
    {
        let first = Path::new(&*String::from_utf8_lossy(name))
            .components()
            .next()
            .map(|first| first.as_os_str().to_owned());
        if first.as_deref() == Some(OsStr::new(".cindy-worktrees")) {
            continue;
        }
        let Ok(name) = std::str::from_utf8(name) else {
            failures.push(format!(
                "{}: file name not supported",
                String::from_utf8_lossy(name)
            ));
            continue;
        };
        let path = Path::new(name);
        if !path.is_file() {
            continue;
        }
        let shown = path.display();
        let Ok(bytes) = fs::read(path) else {
            failures.push(format!("{shown} could not be read"));
            continue;
        };
        if bytes.is_empty() || bytes.contains(&0) {
            continue;
        }
        let lines: Vec<&[u8]> = bytes
            .strip_suffix(b"\n")
            .unwrap_or(&bytes)
            .split(|byte| *byte == b'\n')
            .collect();
        let hits = |pattern: &Regex| -> Vec<usize> {
            (1..=lines.len())
                .filter(|n| pattern.is_match(lines[n - 1]))
                .collect()
        };
        report(&mut failures, path, "a credential", hits(&credential));
        let name = path.file_name().and_then(OsStr::to_str);
        if matches!(name, Some("Cargo.lock" | "package-lock.json")) {
            continue;
        }
        if lines.len() > 1000 {
            failures.push(format!("{shown} has {} lines", lines.len()));
        }
        if path.extension() != Some(OsStr::new("rs")) {
            continue;
        }
        report(
            &mut failures,
            path,
            "a multi-line comment",
            comments.multi(&lines),
        );
    }
    if failures.is_empty() {
        return Ok(());
    }
    for failure in &failures {
        println!("{failure}");
    }
    Err(format!("{} findings above", failures.len()))
}

/// Comment lines by line patterns alone, no parser of Rust.
struct Comments {
    comment: Regex,
    block: Regex,
    doc: Regex,
}

impl Comments {
    fn new() -> Self {
        Self {
            comment: Regex::new(r"^[[:space:]]*//($|[^/!]|//)").expect("a valid pattern"),
            block: Regex::new(r"^[[:space:]]*/\*($|[^*!]|\*\*|\*/)").expect("a valid pattern"),
            doc: Regex::new(r"^[[:space:]]*/\*(!|\*([^*/]|$))").expect("a valid pattern"),
        }
    }

    /// The second of two plain `//` lines in a row, and each line opening a plain `/*`; lines from a `/**` or `/*!` opener to its `*/` are documentation.
    fn multi(&self, lines: &[&[u8]]) -> Vec<usize> {
        let closes = |rest: &[u8]| rest.windows(2).any(|pair| pair == b"*/");
        let mut multi = Vec::new();
        let mut previous = false;
        let mut doc = false;
        for (index, line) in lines.iter().enumerate() {
            if doc {
                doc = !closes(line);
                previous = false;
                continue;
            }
            if let Some(opener) = self.doc.find(line) {
                doc = !closes(&line[opener.end()..]);
                previous = false;
                continue;
            }
            let this = self.comment.is_match(line);
            if this && previous {
                multi.push(index + 1);
            }
            if !this && self.block.is_match(line) {
                multi.push(index + 1);
            }
            previous = this;
        }
        multi
    }
}

fn report(failures: &mut Vec<String>, path: &Path, what: &str, lines: Vec<usize>) {
    if lines.is_empty() {
        return;
    }
    let lines: Vec<String> = lines.iter().map(usize::to_string).collect();
    failures.push(format!(
        "{}: {what} at line {}",
        path.display(),
        lines.join(" ")
    ));
}

#[cfg(test)]
mod tests {
    use super::Comments;

    fn multi(text: &str) -> Vec<usize> {
        let lines: Vec<&[u8]> = text.lines().map(str::as_bytes).collect();
        Comments::new().multi(&lines)
    }

    #[test]
    fn plain_comments_of_two_lines_fail_and_doc_comments_pass() {
        assert_eq!(multi("// one\n// two\nfn f() {}"), [2]);
        assert_eq!(multi("/* one\ntwo */"), [1]);
        let none: [usize; 0] = [];
        assert_eq!(multi("/// one\n/// two\n//! three\n//! four"), none);
        assert_eq!(multi("/** one */\n/*! two */"), none);
    }

    #[test]
    fn lines_inside_a_doc_block_are_documentation() {
        let doc = "/**\n```\n// one\n// two\n```\n*/\n// three\n// four";
        assert_eq!(multi(doc), [8]);
        let inner = "/*!\n// one\n// two\n*/\n// three\n// four";
        assert_eq!(multi(inner), [6]);
    }
}
