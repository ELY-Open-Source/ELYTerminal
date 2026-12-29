# AGENTS.md

ELYTerminal. A terminal on GPUI and Ely components. `PRD.md` says what it does; `TASKS.md` says how far it is; `tasks/acceptance.md` checks the PRD line by line. The stack is `Cargo.toml`, the layout is the tree, the commands are `scripts/`; read them, not a summary. Past decisions in full: `git log -p AGENTS.md`.

## Gate

The only proof of done is a passing verify. Command: `cargo verify`

verify is the same command on Windows, macOS and Linux: write it in the project's own language or task runner, not a shell script, with no hard-coded path separators or system commands. CI runs verify once on each of the three systems.

verify runs, in order: format and lint, type check, build, tests, one real run (start the app or an example and walk the main flow), and this repository's mechanical rules. A non-zero exit code means not done. It must run in several worktrees at once: no hard-coded ports or data directories, and it does not scan `.cindy-worktrees/`.

Mechanical rules are implemented only with existing lint and tools; don't write your own parser. What existing tools can't check stays below as a written rule. verify checks: no hand-written source file over 1000 lines; no unused code; comments at most 1 line, doc comments excepted.

## Rules

Only what a machine can't check, 12 at most.

1. Don't guess. Check the code and docs for APIs, interfaces and requirements first; reuse what exists instead of creating something new.
2. Do only what is asked. No abstraction layers, no extension points, no changes to unrelated code.
3. Errors must surface. No swallowed errors, no fallbacks; fix the root cause. If you can't locate it, add logs and report "insufficient information". Leave logs on critical paths.
4. To fix a bug, first write a test that fails, preferably a property test, then change the code.
5. Never loosen checks. Don't skip tests, don't add sleeps or retries, don't delete assertions.
6. Write nothing outside the project directory, except the toolchain's own caches.
7. User-facing copy uses the exact text in the task description; if it's missing, report BLOCKED instead of writing it yourself.
8. Log every state change on a key path with `log`: spawn, exit, folder change, settings load and save, blur path. An error names its owner and what failed.
9. No versioned names, no compatibility shims.
10. Colors, sizes and radii come from Ely's theme; gaps use gpui's rem helpers.
11. No credentials in the repo. Pushes pass the token as an `http.extraHeader` on the command line.
12. Rule 6 excepts the system temp folder through `mktemp`, removed on exit, as the release scripts use it, and the remote check's folder.

## Self-evolution

When the same kind of problem happens twice, turn it into a check in verify and delete the text it replaces. Only what a machine can't check gets a line under Rules; at 12, delete one before adding one. Loosening or removing a check, or changing REVIEW.md, can only be proposed; a person decides.

## Process

- Upkeep runs from one Cindy session on the Windows PC, which keeps the five ELY repositories (the owner, 2026-12-29), New York time. Its four schedules are the only upkeep, the Mac mini's and Lody's being gone; they post into that session, so none run side by side. What was read, each batch and its release's progress sit in that session's store; TASKS.md records the work.
- Each day at 02:30 a scan reads new issues, PRs and their replies, gpui and Ely against their upstreams, `ely-gpui-pre` (branches, pinned rev, tests), and CI on `main`. Only a GitHub issue, a pull request or an upstream version that moved becomes a line in TASKS.md's newest `## 工作清单` section, worked top to bottom; a flaky test, a single red run or a fault no issue names is a note there, and a `main` that stays red is mended before a release; before Tuesday's freeze it joins that week's release, which waits for it.
- Each Tuesday at 12:00 the week freezes, and the freeze does a scan of its own. Scans go on after it, their new lines going to next week. An upstream that moves after the freeze waits for the release. A proposal the owner has not taken is listed apart and holds nothing back.
- Formal builds and publishing start only from 02:30 up to 09:00, the first window being Wednesday's; a build counts from the compile that makes the shipped binary, and may end later and wait as a draft. The release is patch plus 1, with an update film of about a minute in `promo/VERSION` and notes in English, then Chinese.
- The lead implements each line itself on `main` in this checkout: no worktree, no new branch, at most 3 subagents at once. Issue and PR upkeep may batch up to 8 lines into one review.
- Cindy Orca Workers serve the lead session. advisor, reviewer and writer share its checkout and are read-only: advisor advises on the split, a second FAIL's root cause, a debugging stall and the final check, and reviewer's verdict decides; reviewer passes or returns each item; writer writes all copy, interface text, docs, issue replies and release notes.
- A line goes: copy from writer if any; the lead implements it and `cargo verify` passes; the lead stages every file (`git add -A`) and hands reviewer the range `HEAD..<git stash create hash>`, three rounds at most, each must-fix tagged blocking or deferrable; on PASS the line is committed and pushed, any remote check runs at that SHA, then the line is ticked. One review batches only lines with no code or with disjoint files. After a third FAIL: findings all deferrable, it is committed and each becomes a later line if its line came from an issue or a pull request, else a note; a blocking one makes it `[!]`, its staged diff kept as the tag `failed/<number>` on its `git stash create` commit, pushed, shown whole by `git show --stat` and then removed from the checkout, and the lines waiting on it `[~]`.
- The real run starts the app with its own data folder under `target`, and proves a window opened, a shell spawned and a typed marker came back from the PTY.
- The remote check, by hand, on `ely-windows` and `ely-linux` over their ssh names and keys: a fresh clone of the named SHA from origin in a new folder, on Windows under the signed-in `runner` account's folder and started in its desktop by a scheduled task, on Linux under the home and run under Xvfb, outside `/tmp`, `/dev/shm` and `$TMPDIR`, which the app takes as temporary, so the graphics tests that take the checkout's `target` as an outside folder pass; `cargo --version` naming huacnlee; `cargo verify` exiting 0 with its three proofs; the folder removed after and shown gone.
- Tests run on macOS on the Mac mini, on Windows and Linux x86_64 on the owner's server (`ely-windows`, Windows 11, in its signed-in desktop; `ely-linux`, Debian 12, under Xvfb), and on Linux arm64 on the arm64 Omarchy machine; never on the owner's PC. Every machine builds with huacnlee's cargo. An outside pull request's code runs on GitHub's machines alone.

## Decisions no code holds

- The terminal engine is ELYTerminal's own on `alacritty_terminal`, not Ely's `Terminal`. Git runs through its command line, not libgit2. License MIT.
- Settings refuse unknown fields; a bad settings file stops the start, names the field and is never overwritten, a newer version's file in an older one too. A value naming a program, folder or picture that is gone does not: the start and New session run the default shell or start in Home and say so in a dialog, and only a newly set one is refused.
- Settings stay as few as can be, and the settings window as simple: common rows, the rest under Advanced.
- Rejected, not to redo: bash integration through Ghostty's `--posix` and `ENV` (macOS's bash 3.2 ignores `ENV`); arguments in Shell (Folder and WSL's home answer its cases); Unicode placeholders in the tap for APC (a vte fork carries it); whole-buffer tap reads (2 KB leaves room for a mark's rewrite); a file watcher for Files (polling: Windows holds watched folders, WSL shares send no changes); prompt marks through `zle-line-init` and `reset-prompt` (dropped after four reviews); guessed mouse reports on the alternate screen; a `WT_SESSION` start rule; `KITTY_WINDOW_ID` (programs ask kitty graphics by `a=q`); Ely's `OverflowMenu` for commands (it does not scroll); an extend-always background; passing presses through Ely's clear pixels.
- The owner's choices: the pointer over the grid is the arrow, not an I-beam; the cursor glides by default; a drop after typing with no pointer move does nothing; on Linux a fallback font carries the next character of a cluster; a syllable wider than its cells overlaps the next.
- Accepted limits: on Linux gpui closes and replaces no notification, and a key's own character cannot be found (Shift with a symbol goes as the symbol); gpui's `org_kde_kwin_blur` on KDE's Wayland covers the resize margin; a shell behind ssh, mosh or a container keeps what its own group reported; a window kept above an active terminal lies under Ely; gpui knows an X screen, not its monitors, so on X11 a place kept on a monitor that left opens there, not centered, while its center still lies on the shrunk screen; a Wayland forwarder that switches layout with no mask leaves the group where the last mask put it; macOS's Dock Quit and a logout go unasked; Windows' own Settings list packaged terminals alone; fish's D read while a dead job's group holds the terminal resets nothing; after a non-mouse event the scrollbar thumb under a still pointer errs thin until the next pointer move; `-e` words must be UTF-8; a key released before gpui presents a scrolled frame can run a snippet shown out of view; a path or font named with a line break cannot be set; on X11, a window manager without `_NET_CLIENT_LIST_STACKING` and other apps' override-redirect windows (menus, tooltips) do not clip Ely.
- Exit conditions: `vendor/conpty` stays on ConPTY 1.24 until microsoft/terminal#19621 closes; `vendor/xim-ctext` goes once zed-xim takes a released decoder that reads as libX11 does; `ely-gpui-pre`'s gpui_platform_windows fallback-face patch goes once gpui draws a fallback run with its served face.
- Release: dispatch the Release workflow only once the draft holds the Windows and Linux builds. Cancel stale queued CI runs before a new runner registers, or it runs every one. Install guides never advise turning Defender off for a false positive.
