//! `scripts/lint.sh`'s rules by its own patterns: 1000 lines, credentials; in Rust, comments, versioned names, color literals.

use std::{ffi::OsStr, fs, path::Path, process::Command};

use regex::bytes::Regex;

/// Every file `git ls-files -co --exclude-standard` lists: tracked, or untracked and not ignored.
pub fn check() -> Result<(), String> {
    let credential = Regex::new(
        r#"gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|AKIA[0-9A-Z]{16}|xox[abprs]-[A-Za-z0-9-]{10,}|sk-[A-Za-z0-9]{32,}"#,
    );
    let comment = Regex::new(r"^[[:space:]]*//");
    let block = Regex::new(r"^[[:space:]]*/\*");
    let versioned = Regex::new(
        r#"^[[:space:]]*(pub(\([a-z: ]+\))?[[:space:]]+)?((async|const|unsafe|default|extern( "[^"]*")?)[[:space:]]+)*(fn|struct|enum|union|const|static|mod|trait|type|macro_rules!|let( mut)?)[[:space:]]+[A-Za-z_][A-Za-z0-9_]*(_[vV][0-9]+|[a-z]V[0-9]+)\b"#,
    );
    let color = Regex::new(r"\b(rgb|rgba)\(0x[0-9A-Fa-f_]{6,}\)|\bhsla\([0-9]");
    let (credential, comment, block, versioned, color) = (
        credential.expect("a valid pattern"),
        comment.expect("a valid pattern"),
        block.expect("a valid pattern"),
        versioned.expect("a valid pattern"),
        color.expect("a valid pattern"),
    );
    let themes = Path::new("src").join("themes");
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
        let mut multi = Vec::new();
        let mut previous = false;
        for (index, line) in lines.iter().enumerate() {
            let this = comment.is_match(line);
            if this && previous {
                multi.push(index + 1);
            }
            if !this && block.is_match(line) {
                multi.push(index + 1);
            }
            previous = this;
        }
        report(&mut failures, path, "a multi-line comment", multi);
        report(&mut failures, path, "a versioned name", hits(&versioned));
        if !path.starts_with(&themes) {
            report(
                &mut failures,
                path,
                "a color literal outside src/themes",
                hits(&color),
            );
        }
    }
    if failures.is_empty() {
        return Ok(());
    }
    for failure in &failures {
        println!("{failure}");
    }
    Err(format!("{} findings above", failures.len()))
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
