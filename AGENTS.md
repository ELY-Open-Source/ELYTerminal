# AGENTS.md

ELYTerminal. A terminal on GPUI and Ely components. `PRD.md` says what it does; `TASKS.md` says how far it is; `tasks/acceptance.md` checks the PRD line by line. The stack is `Cargo.toml`, the layout is the tree, the commands are `scripts/`; read them, not a summary. Past decisions in full: `git log -p AGENTS.md`.

## Check

`scripts/check.sh`: fmt, clippy `-D warnings` (dead code among it), tests, then `scripts/lint.sh` (1000 lines a file, credentials, and the partial checks below). CI runs clippy and `lint.sh` on every system.

## Rules

- Comments are one short line, and rare; `lint.sh` refuses two `//` lines in a row and a line opening `/*`.
- Fail fast. No silent fallbacks. An error names its owner and what failed.
- Log every state change on a key path with `log`: spawn, exit, folder change, settings load and save, blur path.
- No versioned names (`lint.sh` holds declarations), no compatibility shims.
- Colors, sizes and radii come from Ely's theme; `lint.sh` holds color literals outside `src/themes`. Gaps use gpui's rem helpers.
- No credentials in the repo; `lint.sh` holds only the common token patterns.
- Pushes pass the token as an `http.extraHeader` on the command line.
- Upkeep runs from two Cindy schedules on the Windows PC, New York time: "ELYTerminal 12-hour scan" and "ELYTerminal Tuesday freeze and release". A run the Lody session already recorded in TASKS.md is skipped. Every 12 hours, at 00:00 and 12:00, a scan reads new issues, PRs and their replies, gpui-pre and Ely against their upstreams, and CI on `main`. New work becomes a line in TASKS.md's newest `## 工作清单` section and is worked top to bottom; before Tuesday's freeze it joins that week's release, which waits for it. Each Tuesday at 12:00 the week freezes. The release follows about Wednesday at patch plus 1, with an update film of about a minute in `promo/VERSION` and notes in English, then Chinese.
- Three Cindy Orca Workers serve the main session: advisor, reviewer and writer. They share its checkout and are read-only. advisor judges the split, root causes and the final check. reviewer passes or returns each item, three rounds at most, then `[!]`. writer writes all copy: interface text, docs, issue replies and release notes.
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
