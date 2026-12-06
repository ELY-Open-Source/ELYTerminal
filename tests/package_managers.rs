//! Reruns of scripts/package-managers.sh against stub `git`, `gh` and `cargo`, with local remotes.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const VERSION: &str = "9.8.7";
const SUM: &str = "ab01ab01ab01ab01ab01ab01ab01ab01ab01ab01ab01ab01ab01ab01ab01ab01";
const PLACE: &str = "manifests/e/ELYOpenSource/ELYTerminal";
const BRANCH: &str = "elyterminal-9.8.7";

type Files = Vec<(String, String)>;
type Branch<'a> = (&'a str, &'a [Files]);

const GIT: &str = r#"#!/bin/sh
printf 'git %s\n' "$*" >>"$STUB_LOG"
for a do
  shift
  case $a in
    https://github.com/*) a=$STUB_REMOTES/${a##*/} ;;
    http://* | ssh://* | git@*) echo "git stub: $a reaches out" >&2; exit 1 ;;
  esac
  set -- "$@" "$a"
done
PATH=${PATH#*:}
case " $* " in *" ls-remote "*) moving=$STUB_MOVE_TO ;; *) moving= ;; esac
git "$@" || exit
if [ -n "$moving" ] && [ ! -e "$STUB_LOG.moved" ]; then
  : >"$STUB_LOG.moved"
  git -C "$STUB_REMOTES/winget-pkgs.git" update-ref refs/heads/elyterminal-9.8.7 "refs/heads/$moving"
fi
"#;

const GH: &str = r#"#!/bin/sh
printf 'gh %s\n' "$*" >>"$STUB_LOG"
case "$1 $2" in
  "release view") echo "sha256:$STUB_SUM" ;;
  "auth token") echo stub-token ;;
  "api user") echo tester ;;
  "repo fork") ;;
  "repo sync") [ -z "$STUB_SYNC_FAILS" ] || { echo "gh stub: the fork has diverged" >&2; exit 1; } ;;
  "api repos/microsoft/winget-pkgs/contents/"*) ;;
  "api repos/microsoft/winget-pkgs/compare/master...tester:"*)
    fork=$STUB_REMOTES/winget-pkgs.git
    git -C "$fork" rev-list --count "main..${2##*:}"
    git -C "$fork" diff --name-only -M "main...${2##*:}" ;;
  "api repos/microsoft/winget-pkgs/compare/"*"...master")
    fork=$STUB_REMOTES/winget-pkgs.git
    parent=${2##*/compare/}
    parent=${parent%...master}
    if [ "$(git -C "$fork" rev-parse main)" = "$parent" ]; then echo identical
    elif git -C "$fork" merge-base --is-ancestor "$parent" main; then echo ahead
    else echo diverged; fi ;;
  "pr view") git -C "$STUB_REMOTES/winget-pkgs.git" rev-parse refs/heads/elyterminal-9.8.7 ;;
  "pr list") [ -z "$STUB_PRS" ] || printf '%s\n' "$STUB_PRS" ;;
  "pr create") echo https://github.com/microsoft/winget-pkgs/pull/1 ;;
  *) echo "gh stub: no answer for $*" >&2; exit 1 ;;
esac
"#;

const CARGO: &str = r#"#!/bin/sh
printf 'cargo %s\n' "$*" >>"$STUB_LOG"
echo "path+file:///stub/elyterminal#$STUB_VERSION"
"#;

fn slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn fill(template: &str) -> String {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(template);
    fs::read_to_string(&source)
        .unwrap_or_else(|e| panic!("reading {}: {e}", source.display()))
        .replace('\r', "")
        .replace("@VERSION@", VERSION)
        .replace("@DMG_SHA256@", SUM)
        .replace("@ZIP_SHA256@", &SUM.to_uppercase())
}

fn manifests() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/winget");
    let mut names: Vec<String> = fs::read_dir(&dir)
        .expect("packaging/winget lists")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|n| n.ends_with(".yaml"))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|n| {
            let text = fill(&format!("packaging/winget/{n}"));
            (n, text)
        })
        .collect()
}

struct Case {
    root: PathBuf,
    sync_fails: bool,
    move_to: &'static str,
}

#[cfg(windows)]
fn shell() -> (PathBuf, Option<PathBuf>) {
    let output = Command::new("git")
        .arg("--exec-path")
        .output()
        .expect("git on PATH, whose install holds the sh these tests run");
    let exec = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    let root = exec
        .ancestors()
        .nth(3)
        .expect("git's exec path sits three folders into its install");
    let bin = root.join("usr/bin");
    let sh = bin.join("sh.exe");
    assert!(
        sh.is_file(),
        "no sh at {}, from git --exec-path {}",
        sh.display(),
        exec.display()
    );
    (sh, Some(bin))
}

#[cfg(not(windows))]
fn shell() -> (PathBuf, Option<PathBuf>) {
    (PathBuf::from("sh"), None)
}

impl Case {
    fn new(name: &str) -> Self {
        Self::checkout(name, false)
    }

    fn checkout(name: &str, crlf: bool) -> Self {
        let root = std::env::temp_dir().join(format!(
            "elyterminal-package-managers-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        for dir in [
            "repo/scripts",
            "repo/packaging/homebrew",
            "repo/packaging/winget",
        ] {
            fs::create_dir_all(root.join(dir)).expect("a case folder");
        }
        for dir in ["stub", "remotes", "home", "tmp", "work"] {
            fs::create_dir_all(root.join(dir)).expect("a case folder");
        }
        let mut files = vec![
            "scripts/package-managers.sh".to_string(),
            "packaging/homebrew/elyterminal.rb".to_string(),
        ];
        files.extend(
            manifests()
                .into_iter()
                .map(|(n, _)| format!("packaging/winget/{n}")),
        );
        let own = Path::new(env!("CARGO_MANIFEST_DIR"));
        for file in files {
            let text = fs::read_to_string(own.join(&file)).expect("a repository file");
            let mut text = text.replace('\r', "");
            if crlf && file.starts_with("packaging/") {
                text = text.replace('\n', "\r\n");
            }
            fs::write(root.join("repo").join(&file), text).expect("a copy");
        }
        if crlf {
            fs::write(root.join("home/gitconfig"), "[core]\n\tautocrlf = true\n")
                .expect("a git config");
        }
        for (name, text) in [("git", GIT), ("gh", GH), ("cargo", CARGO)] {
            let path = root.join("stub").join(name);
            fs::write(&path, text).expect("a stub");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
            }
        }
        Case {
            root,
            sync_fails: false,
            move_to: "",
        }
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .env("HOME", self.root.join("home"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.root.join("home/gitconfig"))
            .env("GIT_AUTHOR_NAME", "stub")
            .env("GIT_AUTHOR_EMAIL", "stub@example.invalid")
            .env("GIT_COMMITTER_NAME", "stub")
            .env("GIT_COMMITTER_EMAIL", "stub@example.invalid")
            .env("TMPDIR", self.root.join("tmp"));
        command
    }

    fn git(&self, dir: &Path, args: &[&str]) -> String {
        self.git_in(dir, args, "")
    }

    fn git_in(&self, dir: &Path, args: &[&str], input: &str) -> String {
        use std::io::Write;
        let mut child = self
            .command("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("git runs");
        child
            .stdin
            .take()
            .expect("its input")
            .write_all(input.as_bytes())
            .expect("git reads");
        let output = child.wait_with_output().expect("git ends");
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    // Names starting `rm:` delete a path; `link:` makes a symlink through the index, so Windows needs none.
    fn commit(&self, work: &Path, files: &[(String, String)], message: &str) {
        let mut links = Vec::new();
        for (name, text) in files {
            if let Some(path) = name.strip_prefix("rm:") {
                fs::remove_file(work.join(path)).expect("a fixture file to remove");
            } else if let Some(path) = name.strip_prefix("link:") {
                links.push((path, text));
            } else {
                let path = work.join(name);
                fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
                fs::write(path, text).expect("a fixture file");
            }
        }
        self.git(work, &["add", "-A"]);
        for (path, target) in links {
            let blob = self.git_in(work, &["hash-object", "-w", "--stdin"], target);
            let entry = format!("120000,{blob},{path}");
            self.git(work, &["update-index", "--add", "--cacheinfo", &entry]);
        }
        self.git(work, &["commit", "-q", "-m", message]);
    }

    fn remote(&self, name: &str, main: &[(String, String)], branches: &[Branch]) {
        let work = self.root.join("work").join(name);
        self.git(&self.root, &["init", "-q", "-b", "main", &slash(&work)]);
        let mut first = vec![("README.md".to_string(), "fixture\n".to_string())];
        first.extend_from_slice(main);
        self.commit(&work, &first, "fixture");
        for (branch, commits) in branches {
            self.git(&work, &["checkout", "-q", "-b", branch, "main"]);
            for files in commits.iter() {
                self.commit(&work, files, "branch");
            }
            self.git(&work, &["checkout", "-q", "-f", "main"]);
        }
        let bare = self.root.join("remotes").join(format!("{name}.git"));
        self.git(
            &self.root,
            &["clone", "-q", "--bare", &slash(&work), &slash(&bare)],
        );
    }

    fn fork(&self, commits: &[Vec<(String, String)>]) {
        let branches: &[Branch] = if commits.is_empty() {
            &[]
        } else {
            &[(BRANCH, commits)]
        };
        self.remote("winget-pkgs", &[], branches);
    }

    fn sha(&self, branch: &str) -> String {
        let bare = self.root.join("remotes/winget-pkgs.git");
        self.git(&bare, &["rev-parse", &format!("refs/heads/{branch}")])
    }

    fn open(&self) -> String {
        format!(
            "OPEN https://github.com/microsoft/winget-pkgs/pull/7 {}",
            self.sha(BRANCH)
        )
    }

    fn run(&self, mode: &str, prs: &str) -> Run {
        let log = self.root.join("calls");
        let path = std::env::var_os("PATH").expect("PATH");
        let (sh, bin) = shell();
        let mut paths = vec![self.root.join("stub")];
        paths.extend(bin);
        paths.extend(std::env::split_paths(&path));
        let output = self
            .command(&slash(&sh))
            .arg(slash(&self.root.join("repo/scripts/package-managers.sh")))
            .arg(mode)
            .env("PATH", std::env::join_paths(paths).expect("a PATH"))
            .env("STUB_LOG", slash(&log))
            .env("STUB_REMOTES", slash(&self.root.join("remotes")))
            .env("STUB_SUM", SUM)
            .env("STUB_VERSION", VERSION)
            .env("STUB_PRS", prs)
            .env("STUB_SYNC_FAILS", if self.sync_fails { "1" } else { "" })
            .env("STUB_MOVE_TO", self.move_to)
            .output()
            .unwrap_or_else(|e| panic!("{} runs scripts/package-managers.sh: {e}", sh.display()));
        let calls = fs::read_to_string(&log).unwrap_or_default();
        Run { output, calls }
    }

    fn branch_file(&self, name: &str) -> String {
        let bare = self.root.join("remotes/winget-pkgs.git");
        let output = self
            .command("git")
            .arg("-C")
            .arg(&bare)
            .args(["show", &format!("{BRANCH}:{PLACE}/{VERSION}/{name}")])
            .output()
            .expect("git runs");
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct Run {
    output: Output,
    calls: String,
}

impl Run {
    fn count(&self, prefix: &str, word: &str) -> usize {
        self.calls
            .lines()
            .filter(|l| l.starts_with(prefix) && l.split(' ').any(|w| w == word))
            .count()
    }

    fn pushes(&self) -> usize {
        self.count("git ", "push")
    }

    fn opened(&self) -> usize {
        self.calls
            .lines()
            .filter(|l| l.starts_with("gh pr create"))
            .count()
    }

    fn said(&self) -> String {
        format!(
            "{}{}\ncalls:\n{}",
            String::from_utf8_lossy(&self.output.stdout),
            String::from_utf8_lossy(&self.output.stderr),
            self.calls
        )
    }

    fn passed(&self) -> bool {
        self.output.status.success()
    }
}

fn versioned(files: Vec<(String, String)>) -> Vec<(String, String)> {
    files
        .into_iter()
        .map(|(n, t)| (format!("{PLACE}/{VERSION}/{n}"), t))
        .collect()
}

#[test]
fn winget_with_its_branch_and_no_pull_request_opens_one_and_pushes_nothing() {
    let case = Case::new("winget-branch");
    case.fork(&[versioned(manifests())]);
    let run = case.run("--winget", "");
    assert!(run.passed(), "{}", run.said());
    assert_eq!(run.pushes(), 0, "{}", run.said());
    assert_eq!(run.opened(), 1, "{}", run.said());
    assert!(run.said().contains("nothing pushed"), "{}", run.said());
}

#[test]
fn winget_with_its_branch_and_pull_request_does_nothing() {
    let case = Case::new("winget-both");
    case.fork(&[versioned(manifests())]);
    let run = case.run("--winget", &case.open());
    assert!(run.passed(), "{}", run.said());
    assert_eq!(run.pushes(), 0, "{}", run.said());
    assert_eq!(run.opened(), 0, "{}", run.said());
    assert!(
        run.said().contains("found the pull request"),
        "{}",
        run.said()
    );
}

#[test]
fn winget_from_nothing_pushes_its_branch_and_opens_one_pull_request() {
    let case = Case::new("winget-fresh");
    case.fork(&[]);
    let run = case.run("--winget", "");
    assert!(run.passed(), "{}", run.said());
    assert_eq!(run.pushes(), 1, "{}", run.said());
    assert_eq!(run.opened(), 1, "{}", run.said());
    for (name, text) in manifests() {
        assert_eq!(case.branch_file(&name), text, "{name} on the pushed branch");
    }
}

#[test]
fn winget_stops_at_a_closed_pull_request() {
    let case = Case::new("winget-closed");
    case.fork(&[versioned(manifests())]);
    let closed = "CLOSED https://github.com/microsoft/winget-pkgs/pull/7";
    let run = case.run("--winget", closed);
    assert!(!run.passed(), "{}", run.said());
    assert_eq!(run.pushes() + run.opened(), 0, "{}", run.said());
}

#[test]
fn winget_stops_at_a_branch_that_differs() {
    let case = Case::new("winget-differs");
    let mut files = manifests();
    files[0].1.push_str("# changed\n");
    case.fork(&[versioned(files)]);
    let run = case.run("--winget", "");
    assert!(!run.passed(), "{}", run.said());
    assert_eq!(run.pushes() + run.opened(), 0, "{}", run.said());
}

fn tap(case: &Case, cask: String) {
    case.remote(
        "homebrew-tap",
        &[("Casks/elyterminal.rb".into(), cask)],
        &[],
    );
}

#[test]
fn tap_holding_this_cask_pushes_nothing() {
    let case = Case::new("tap-same");
    tap(&case, fill("packaging/homebrew/elyterminal.rb"));
    let run = case.run("--tap", "");
    assert!(run.passed(), "{}", run.said());
    assert_eq!(run.pushes(), 0, "{}", run.said());
    assert!(run.said().contains("already holds"), "{}", run.said());
}

#[test]
fn tap_holding_this_cask_in_a_crlf_checkout_pushes_nothing() {
    let case = Case::checkout("tap-crlf", true);
    tap(&case, fill("packaging/homebrew/elyterminal.rb"));
    let run = case.run("--tap", "");
    assert!(run.passed(), "{}", run.said());
    assert_eq!(run.pushes(), 0, "{}", run.said());
    assert!(run.said().contains("already holds"), "{}", run.said());
}

#[test]
fn tap_holding_an_older_cask_takes_one_push() {
    let case = Case::new("tap-older");
    tap(
        &case,
        fill("packaging/homebrew/elyterminal.rb").replace(VERSION, "9.8.6"),
    );
    let run = case.run("--tap", "");
    assert!(run.passed(), "{}", run.said());
    assert_eq!(run.pushes(), 1, "{}", run.said());
}

#[test]
fn tap_holding_this_version_with_other_content_stops() {
    let case = Case::new("tap-differs");
    tap(
        &case,
        fill("packaging/homebrew/elyterminal.rb").replace(SUM, &"cd".repeat(32)),
    );
    let run = case.run("--tap", "");
    assert!(!run.passed(), "{}", run.said());
    assert_eq!(run.pushes(), 0, "{}", run.said());
}

#[test]
fn winget_with_its_pull_request_merged_does_nothing() {
    let case = Case::new("winget-merged");
    case.fork(&[]);
    let merged = "MERGED https://github.com/microsoft/winget-pkgs/pull/7";
    let run = case.run("--winget", merged);
    assert!(run.passed(), "{}", run.said());
    assert_eq!(run.pushes() + run.opened(), 0, "{}", run.said());
}

#[test]
fn winget_stops_at_several_pull_requests() {
    let case = Case::new("winget-several");
    case.fork(&[versioned(manifests())]);
    let several = "CLOSED https://github.com/microsoft/winget-pkgs/pull/6\nOPEN https://github.com/microsoft/winget-pkgs/pull/7";
    let run = case.run("--winget", several);
    assert!(!run.passed(), "{}", run.said());
    assert_eq!(run.pushes() + run.opened(), 0, "{}", run.said());
}

#[test]
fn winget_with_its_branch_on_a_diverged_fork_opens_one_pull_request() {
    let mut case = Case::new("winget-diverged");
    case.sync_fails = true;
    case.fork(&[versioned(manifests())]);
    let run = case.run("--winget", "");
    assert!(run.passed(), "{}", run.said());
    assert_eq!(run.pushes(), 0, "{}", run.said());
    assert_eq!(run.opened(), 1, "{}", run.said());
}

#[test]
fn winget_with_its_branch_and_pull_request_on_a_diverged_fork_does_nothing() {
    let mut case = Case::new("winget-diverged-both");
    case.sync_fails = true;
    case.fork(&[versioned(manifests())]);
    let run = case.run("--winget", &case.open());
    assert!(run.passed(), "{}", run.said());
    assert_eq!(run.pushes() + run.opened(), 0, "{}", run.said());
}

#[test]
fn winget_stops_at_a_branch_with_an_extra_file() {
    let case = Case::new("winget-extra-file");
    let mut files = versioned(manifests());
    files.push(("manifests/x/Other/1.0/Other.yaml".into(), "other\n".into()));
    case.fork(&[files]);
    let run = case.run("--winget", "");
    assert!(!run.passed(), "{}", run.said());
    assert_eq!(run.pushes() + run.opened(), 0, "{}", run.said());
}

#[test]
fn winget_stops_at_a_branch_with_an_unrelated_commit() {
    let case = Case::new("winget-extra-commit");
    let unrelated = vec![("README.md".to_string(), "changed\n".to_string())];
    case.fork(&[unrelated, versioned(manifests())]);
    let run = case.run("--winget", "");
    assert!(!run.passed(), "{}", run.said());
    assert_eq!(run.pushes() + run.opened(), 0, "{}", run.said());
}

const OLD: &str = "manifests/x/Old/1.0/Old.installer.yaml";

fn renamed() -> Vec<(String, String)> {
    let mut files = versioned(manifests());
    files.push((format!("rm:{OLD}"), String::new()));
    files
}

fn old_main() -> Vec<(String, String)> {
    vec![(OLD.to_string(), manifests()[0].1.clone())]
}

#[test]
fn winget_stops_at_a_branch_that_renames_a_file_into_a_manifest() {
    let case = Case::new("winget-rename");
    case.remote("winget-pkgs", &old_main(), &[(BRANCH, &[renamed()])]);
    let run = case.run("--winget", "");
    assert!(!run.passed(), "{}", run.said());
    assert_eq!(run.pushes() + run.opened(), 0, "{}", run.said());
}

#[test]
fn winget_stops_when_its_branch_moves_after_it_was_read() {
    let mut case = Case::new("winget-moved");
    case.move_to = "moved";
    let good = versioned(manifests());
    case.remote(
        "winget-pkgs",
        &old_main(),
        &[(BRANCH, &[good]), ("moved", &[renamed()])],
    );
    let (checked, moved) = (case.sha(BRANCH), case.sha("moved"));
    let run = case.run("--winget", "");
    assert!(!run.passed(), "{}", run.said());
    assert_eq!(run.pushes(), 0, "{}", run.said());
    assert!(run.said().contains(&checked), "{}", run.said());
    assert!(run.said().contains(&moved), "{}", run.said());
}

#[test]
fn winget_stops_at_a_symlink_in_place_of_a_manifest_and_writes_nothing_through_it() {
    let case = Case::new("winget-symlink");
    let outside = case.root.join("outside.txt");
    fs::write(&outside, "outside\n").expect("the outside file");
    let mut files = versioned(manifests());
    let last = files.pop().expect("a manifest");
    files.push((format!("link:{}", last.0), slash(&outside)));
    case.fork(&[files]);
    let run = case.run("--winget", "");
    assert!(!run.passed(), "{}", run.said());
    assert_eq!(run.pushes() + run.opened(), 0, "{}", run.said());
    assert_eq!(
        fs::read_to_string(&outside).expect("the outside file"),
        "outside\n"
    );
}
