# AGENTS.md

ELYTerminal. A terminal on GPUI and Ely components. `PRD.md` says what it does; `TASKS.md` says how far it is; `tasks/acceptance.md` checks the PRD line by line. The stack is `Cargo.toml`, the layout is the tree, the commands are `scripts/`; read them, not a summary. Past decisions in full: `git log -p AGENTS.md`.

## 门禁: the gate

- Done means `./verify` passes; a non-zero exit is not done.
- Required: the gate is one command on Windows, macOS and Linux, written in the project's own language or task runner, not a shell script, with no fixed path separator or system command. Not met today, an open exit condition: `./verify` is a POSIX sh script, by T291's decision, run in Git Bash on Windows.
- Required order: format and lint, type check, build, tests, a real run, this repo's mechanical rules. Not met today, an open exit condition: `./verify` runs cargo (`cargo --version` naming huacnlee), fmt, clippy `-D warnings` (types and unused code among it), tests, `scripts/lint.sh`, release build, a real run, each named as it starts.
- The real run starts the app with its own data folder under `target`, and proves a window opened, a shell spawned and a typed marker came back from the PTY.
- It runs in several worktrees at once: no fixed port or data folder, nothing under `.cindy-worktrees/` scanned.
- Comments are one short line, and rare.
- `lint.sh` holds: no text file over 1000 lines, lockfiles aside; credentials by the common token patterns; and partly, in Rust, two `//` lines in a row (doc comments too) or a line opening `/*`, versioned names, and color literals outside `src/themes`.
- `scripts/check.sh` is its part without the cargo version, the build and the real run.
- Required: CI runs `./verify` on Windows, macOS and Linux. Not met today, an open exit condition: CI runs clippy, tests and `lint.sh` on every system and fmt on macOS, not `./verify`.
- The remote check, by hand, on the Mac and on Omarchy over ssh with `.env`'s login: a fresh clone of the named SHA from origin in a new folder under `/var/tmp`, outside `/tmp`, `/dev/shm` and `$TMPDIR`, which the app takes as temporary, so the graphics tests that take the checkout's `target` as an outside folder pass; `cargo --version` naming huacnlee; `./verify; echo "exit=$?"` printing `exit=0` with its three proofs; the folder removed after and shown gone.

## 规则: rules

Only what no machine checks; twelve at most.

- No guessing. Read the code and docs for an API, interface or need first; reuse before adding.
- Do only what is asked. No layers, no extension points, no unrelated changes.
- Fail fast. No silent fallbacks; fix the root cause. An error names its owner and what failed. A cause not found gets logs and the report "not enough information".
- Log every state change on a key path with `log`: spawn, exit, folder change, settings load and save, blur path.
- A bug fix starts with a test that fails, a property test where one fits.
- No check is loosened: no skipped test, no added sleep or retry, no removed assertion.
- Nothing is written outside the project except the toolchain's caches, the system temp folder through `mktemp`, removed on exit, as the release scripts use it, and the remote check's folder.
- User-visible text is the task's own words; where it is missing, report BLOCKED, do not write it.
- No versioned names (`lint.sh` holds declarations), no compatibility shims.
- Colors, sizes and radii come from Ely's theme; `lint.sh` holds color literals outside `src/themes`. Gaps use gpui's rem helpers.
- No credentials in the repo; `lint.sh` holds only the common token patterns.
- Pushes pass the token as an `http.extraHeader` on the command line.

## 自进化: self-evolution

- A kind of problem seen twice becomes a check in `./verify`, and the text it replaces goes.
- Only what no machine can check becomes a line in 规则; at twelve, one goes before one comes.
- Loosening or removing a check, or changing REVIEW.md, is only proposed; a person decides.

## Process

- Upkeep runs from two Cindy schedules on the Windows PC, New York time: "ELYTerminal 12-hour scan" and "ELYTerminal Tuesday freeze and release". They are the only upkeep; the Lody schedules are off. Both post into the lead session, so they never run side by side.
- Every 12 hours, at 00:00 and 12:00, a scan reads new issues, PRs and their replies, gpui-pre and Ely against their upstreams, and CI on `main`. New work becomes a line in TASKS.md's newest `## 工作清单` section and is worked top to bottom; before Tuesday's freeze it joins that week's release, which waits for it.
- Each Tuesday at 12:00 the week freezes, and the freeze does that slot's scan. A scan while a freeze is unreleased still scans and records its new lines for next week.
- The release follows about Wednesday at patch plus 1, with an update film of about a minute in `promo/VERSION` and notes in English, then Chinese.
- The lead splits, dispatches, merges and records, and writes no feature code; that is the devs', in their worktrees.
- Cindy Orca Workers serve the lead session. reviewer and writer share its checkout and are read-only: reviewer passes or returns each item; writer writes all copy, interface text, docs, issue replies and release notes.
- dev-1 to dev-5 each work in their own worktree, one line at a time.
- A line goes: the lead dispatches it to a dev; reviewer reviews it, three rounds at most; the PASS hash is merged and `./verify` passes on main; a third FAIL makes it `[!]`, its work kept as `failed/<number>`, and the lines waiting on it `[~]`.
- Tests run on macOS on the Mac mini, Windows on the Windows PC and its Hyper-V VM `ElyWin10` (Windows 10 22H2), and Linux on Omarchy, natively and in CI's image `docker.gitea.com/runner-images:ubuntu-24.04` through its Docker. Every machine builds with huacnlee's cargo.

## Decisions no code holds

- The terminal engine is ELYTerminal's own on `alacritty_terminal`, not Ely's `Terminal`. Git runs through its command line, not libgit2. License MIT.
- Settings refuse unknown fields; a bad settings file stops the start, names the field and is never overwritten, a newer version's file in an older one too.
- Settings stay as few as can be, and the settings window as simple: common rows, the rest under Advanced.
- Rejected, not to redo: bash integration through Ghostty's `--posix` and `ENV` (macOS's bash 3.2 ignores `ENV`); arguments in Shell (Folder and WSL's home answer its cases); Unicode placeholders in the tap for APC (a vte fork carries it); whole-buffer tap reads (2 KB leaves room for a mark's rewrite); a file watcher for Files (polling: Windows holds watched folders, WSL shares send no changes); prompt marks through `zle-line-init` and `reset-prompt` (dropped after four reviews); guessed mouse reports on the alternate screen; a `WT_SESSION` start rule; `KITTY_WINDOW_ID` (programs ask kitty graphics by `a=q`); Ely's `OverflowMenu` for commands (it does not scroll); carrying Ely's two vendored gpui patches (deferred-layer hitbox priority, Windows pointer exit); an extend-always background; passing presses through Ely's clear pixels.
- The owner's choices: the pointer over the grid is the arrow, not an I-beam; the cursor glides by default; a drop after typing with no pointer move does nothing; on Linux a fallback font carries the next character of a cluster; a syllable wider than its cells overlaps the next.
- Accepted limits: on Linux gpui closes and replaces no notification, and a key's own character cannot be found (Shift with a symbol goes as the symbol); gpui's `org_kde_kwin_blur` on KDE's Wayland covers the resize margin; a shell behind ssh, mosh or a container keeps what its own group reported; a window kept above an active terminal lies under Ely; gpui knows an X screen, not its monitors, so on X11 a place kept on a monitor that left opens there, not centered, while its center still lies on the shrunk screen; a Wayland forwarder that switches layout with no mask leaves the group where the last mask put it; macOS's Dock Quit and a logout go unasked; Windows' own Settings list packaged terminals alone; fish's D read while a dead job's group holds the terminal resets nothing; after a non-mouse event the scrollbar thumb under a still pointer errs thin until the next pointer move; `-e` words must be UTF-8; a key released before gpui presents a scrolled frame can run a snippet shown out of view; a path or font named with a line break cannot be set.
- Exit conditions: `vendor/conpty` stays on ConPTY 1.24 until microsoft/terminal#19621 closes; `vendor/xim-ctext` goes once zed-xim takes a released decoder that reads as libX11 does; the gpui-pre-windows fallback-face patch goes once gpui-pre draws a fallback run with its served face.
- Release: dispatch the Release workflow only once the draft holds the Windows and Linux builds. Cancel stale queued CI runs before a new runner registers, or it runs every one. Install guides never advise turning Defender off for a false positive.
