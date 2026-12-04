# Agent-facing text

The repo holds no skills, Cursor rules or CLAUDE.md. `promo/` is ignored, its briefs not in git. Bytes are git blob sizes at a005631 (LF), not the CRLF checkout.

## Files

| Bytes | File | What it is |
|---:|---|---|
| 304,316 | `AGENTS.md` | root instructions; classified below |
| 195,715 | `TASKS.md` | progress truth; read at each start |
| 138,197 | `tasks/acceptance.md` | PRD checked line by line; restates PRD and code |
| 44,336 | `tasks/reviews-t50-t99.md` | review record; history, no agent reads it |
| 39,303 | `tasks/reviews-t01-t49.md` | review record; history, no agent reads it |
| 37,757 | `PRD.md` | product spec: what to build; judgment, read per item |
| 30,096 | `tasks/reviews-t100-t138.md` | review record; history, no agent reads it |
| 19,482 | `docs/en_us/features.md` | user guide; product copy, not instructions |
| 18,781 | `docs/zh_cn/features.md` | user guide; product copy, not instructions |
| 11,459 | `tasks/reviews.md` | review record; history, no agent reads it |
| 9,180 | `packaging/linux/README.md` | how to build and check Linux packages; restates scripts/linux-*.sh |
| 8,477 | `website/reviews/W7-codex.md` | review record; history, no agent reads it |
| 8,280 | `COPY.md` | the writer's voice rules; judgment |
| 8,145 | `website/reviews/W9-codex.md` | review record; history, no agent reads it |
| 8,130 | `website/reviews/W10-codex.md` | review record; history, no agent reads it |
| 7,599 | `website/reviews/W15-codex.md` | review record; history, no agent reads it |
| 7,484 | `website/reviews/W5-codex.md` | review record; history, no agent reads it |
| 7,286 | `website/reviews/W6-codex.md` | review record; history, no agent reads it |
| 7,263 | `website/reviews/W1-codex.md` | review record; history, no agent reads it |
| 6,468 | `website/reviews/W9-codex-r2.md` | review record; history, no agent reads it |
| 6,455 | `website/reviews/W7-codex-r2.md` | review record; history, no agent reads it |
| 6,416 | `website/reviews/W7-codex-r3.md` | review record; history, no agent reads it |
| 6,332 | `website/reviews/W4-codex.md` | review record; history, no agent reads it |
| 6,242 | `website/reviews/W8-codex.md` | review record; history, no agent reads it |
| 5,952 | `website/reviews/W12-codex.md` | review record; history, no agent reads it |
| 5,911 | `website/reviews/W13-codex.md` | review record; history, no agent reads it |
| 5,647 | `website/reviews/W3-codex.md` | review record; history, no agent reads it |
| 5,389 | `docs/en_us/install.md` | user guide; product copy, not instructions |
| 5,312 | `website/reviews/W11-codex.md` | review record; history, no agent reads it |
| 5,262 | `website/reviews/W11-codex-r3.md` | review record; history, no agent reads it |
| 5,262 | `website/reviews/W12-codex-r2.md` | review record; history, no agent reads it |
| 5,178 | `website/reviews/W6-codex-r2.md` | review record; history, no agent reads it |
| 5,119 | `docs/zh_cn/install.md` | user guide; product copy, not instructions |
| 5,048 | `website/reviews/W2-codex.md` | review record; history, no agent reads it |
| 4,889 | `README.md` | user guide; product copy, not instructions |
| 4,835 | `website/reviews/W3-codex-r2.md` | review record; history, no agent reads it |
| 4,767 | `README_zh.md` | user guide; product copy, not instructions |
| 4,574 | `website/PRD.md` | site spec; judgment |
| 4,464 | `website/reviews/W12-codex-r3.md` | review record; history, no agent reads it |
| 4,387 | `website/reviews/W11-codex-r2.md` | review record; history, no agent reads it |
| 4,305 | `website/reviews/W1-codex-r2.md` | review record; history, no agent reads it |
| 4,264 | `website/reviews/W14-codex.md` | review record; history, no agent reads it |
| 4,120 | `website/reviews/W14-codex-r2.md` | review record; history, no agent reads it |
| 3,828 | `website/TASKS.md` | site progress |
| 3,752 | `website/reviews/W15-codex-r2.md` | review record; history, no agent reads it |
| 2,800 | `docs/zh_cn/keys.md` | user guide; product copy, not instructions |
| 2,747 | `docs/en_us/keys.md` | user guide; product copy, not instructions |
| 2,628 | `website/reviews/W2-codex-r2.md` | review record; history, no agent reads it |
| 2,144 | `website/reviews/W13-codex-r2.md` | review record; history, no agent reads it |
| 2,014 | `vendor/conpty/README.md` | ConPTY's source, version and the rule to stay on 1.24 until microsoft/terminal#19621 closes; judgment |
| 1,326 | `docs/en_us/develop.md` | user guide; product copy, not instructions |
| 1,306 | `docs/zh_cn/develop.md` | user guide; product copy, not instructions |
| 1,197 | `vendor/xim-ctext/README.md` | why the vendored decoder exists; judgment |
| 855 | `.github/pull_request_template.md` | contributors' form |

## AGENTS.md by section

| Section | Bytes | Class | Evidence |
|---|---:|---|---|
| Preamble | 176 | judgment | points agents to PRD.md, TASKS.md and tasks/acceptance.md; no code holds it |
| Stack | 6,116 | restates code | `Cargo.toml` (deps, `[patch.crates-io]` revs), `rust-toolchain.toml`, `vendor/`, `website/package.json`; huacnlee's cargo is judgment |
| Commands | 7,925 | restates code | `scripts/*.sh`, `scripts/*.ps1`, `examples/shot/main.rs` and `examples/update.rs`, `website/package.json`; the check line is kept |
| Layout | 21,015 | restates code | the tree under `src/`, `assets/`, `packaging/`, `vendor/`, `website/`; its `src/main.rs` paragraph stands twice |
| Rules | 1,911 | mixed | per rule below |
| Decisions | 267,173 | mostly restates code | per entry below |

## Rules

| Rule | Class | Mechanism or reason |
|---|---|---|
| Files at or under 1000 lines | enforceable | `scripts/check.sh`; CI runs it on macOS alone |
| Comments one short line | enforceable in part | `scripts/check.sh` refuses two `//` lines in a row; "rare" stays judgment |
| Fail fast, no silent fallback, an error names its owner | judgment | no lint tells a fallback from a default |
| Log every state change on a key path | judgment | no lint knows a key path |
| No dead code | enforceable | `dead_code` under clippy `-D warnings` |
| No versioned names | enforceable | no check yet; T283 adds one on `_v1`, `V2` style names, protocol types aside |
| No compatibility shims | judgment | T272 kept old settings files loading by the owner's word |
| Colors from Ely's theme | enforceable | no check yet; T283 adds one on hex color literals outside `src/themes` and the icon's rig |
| Sizes, radii and gaps from Ely's theme | judgment, not held | 121 `px(` literals outside tests |
| No credential in any file | enforceable | no check yet; T283 adds one on token and key patterns |
| Push token as `http.extraHeader` | judgment | process |
| Upkeep, Roles, test machines | judgment | process; T288 rewrites them for Cindy |

## Decisions

Each entry gets one class: restates code (Evidence names the files that hold the behaviour), history (proofs, measurements, unreproduced reports: no code holds them, and git holds AGENTS.md's past text), superseded (a later entry overrules it), or judgment. Residue is the one line of an entry no file holds: a rejected alternative, an accepted limit, an exit condition, a process step, an owner's choice, or the part a later entry overrules; residue is judgment and waits for T285 and T286. Commit messages here are one line, so an entry's reasons live in AGENTS.md's own history, `git log -p AGENTS.md`.
Paths named Settings › Terminal or Settings › Appearance in entries before #198 name the old pages; #198 maps them to General, Appearance and Shortcuts.

| # | Date | Bytes | Class | Evidence | Residue | Opens with |
|---:|---|---:|---|---|---|---|
| 1 | 2026-10-14 | 206 | judgment | `Cargo.toml`, `src/term/pty.rs` | the engine stays ELYTerminal's own on alacritty_terminal, not Ely's Terminal | ELYTerminal owns its terminal engine on `alacritty_terminal`. Ely's `T… |
| 2 | 2026-10-14 | 139 | restates code | `src/term/tap/folder.rs`, `assets/shell-integration` | none | the working directory comes from OSC 7, read by a tap on the pty reade… |
| 3 | 2026-10-14 | 62 | judgment | `src/git.rs` | git through its command line, not libgit2 | Git through the `git` command line, not libgit2.… |
| 4 | 2026-10-14 | 34 | judgment | `LICENSE` | license MIT | license MIT, as Ely.… |
| 5 | 2026-10-14 | 271 | restates code | `src/term/unix.rs`, `Cargo.toml` | none | on Unix the pty is ELYTerminal's own: alacritty 0.26 ignores `chdir`'s… |
| 6 | 2026-10-14 | 263 | restates code | `src/term/shell.rs`, `assets/shell-integration/bash/elyterminal.bash` | rejected: Ghostty's --posix and ENV, which macOS's bash 3.2 ignores | bash integration loads through `--rcfile`, not Ghostty's `--posix` and… |
| 7 | 2026-10-14 | 292 | restates code | `src/term/paint/glyphs.rs`, `src/term/fonts.rs` | none | icons fall back by hand: a private-use character the font lacks paints… |
| 8 | 2026-10-14 | 541 | restates code | `src/term/boxes.rs`, `src/term/boxes/outline.rs` | none | box drawing (U+2500–U+257F), block elements (U+2580–U+259F) and powerl… |
| 9 | 2026-10-14 | 591 | restates code | `src/term/input.rs`, `src/term/keys.rs`, `src/keymap.rs` | none | keys follow Ghostty's encoder (MIT). Keys the program reads go out fro… |
| 10 | 2026-10-14 | 275 | restates code | `src/term/keys.rs` | none | each kitty flag reshapes only what it names, as kitty's encoder does: … |
| 11 | 2026-10-14 | 202 | restates code | `src/term/input.rs` | none | an input method's commit goes to the program as UTF-8 under every kitt… |
| 12 | 2026-10-14 | 324 | restates code | `src/term/keys.rs`, `src/term/input.rs` | none | what gpui hides from the kitty protocol: a key alone on a modifier sen… |
| 13 | 2026-10-14 | 412 | restates code | `src/term/mac.rs` | none | on macOS, which Option key is down and whether a key repeats come from… |
| 14 | 2026-10-14 | 771 | restates code | `src/term/mouse.rs`, `src/term/tap/modes.rs`, `src/term/pointer.rs` | the pointer over the grid stays the arrow, not Ghostty's I-beam (the owner's word) | mouse reports follow Ghostty's rules: X10 tracking sends presses alone… |
| 15 | 2026-10-14 | 282 | restates code | `src/term/wheel.rs` | none | a wheel notch scrolls 3 lines, as Ghostty's discrete wheel, and on Win… |
| 16 | 2026-10-14 | 724 | restates code | `src/term/pointer/copy.rs`, `src/term/pointer.rs`, `src/term/links.rs` | none | Cmd-C and Cmd-V copy and paste on macOS, Ctrl-Shift-C and Ctrl-Shift-V… |
| 17 | 2026-10-14 | 132 | restates code | `src/term/input.rs` | none | a key's release goes out only when the terminal saw its press, so a ke… |
| 18 | 2026-10-14 | 974 | restates code | `src/term/find.rs` | none | find opens on Cmd-F (Ctrl-Shift-F off macOS) beside the grid, outside … |
| 19 | 2026-10-14 | 646 | restates code | `src/term/view.rs`, `src/term/titles.rs` | none | the program hears focus in and out under mode 1004 when the terminal's… |
| 20 | 2026-10-14 | 1,254 | restates code | `src/workspace.rs`, `src/workspace/toggles.rs` | none | the title bar is transparent, as Ghostty's: the content runs under it,… |
| 21 | 2026-10-14 | 771 | restates code | `src/keymap/table.rs`, `src/workspace/session.rs` | none | session keys are Ghostty's: Cmd-T, Cmd-W, Cmd-1 to Cmd-8, Cmd-9 for th… |
| 22 | 2026-10-14 | 1,203 | restates code | `src/files.rs`, `src/files/list.rs`, `src/files/marks.rs` | none | Files shows the shown session's folder in Ely's `Tree`, not `FileTree`… |
| 23 | 2026-10-14 | 1,002 | restates code | `src/git.rs`, `src/git/diff.rs` | none | git runs in English with `--literal-pathspecs` and without optional lo… |
| 24 | 2026-10-14 | 2,182 | restates code | `src/git/panel.rs`, `src/git/panel/view.rs` | none | the Git panel shows HEAD's branch, or its short commit while detached;… |
| 25 | 2026-10-14 | 1,396 | restates code | `src/settings/window.rs`, `src/settings/program.rs` | none | Cmd-, opens the settings window, or brings the open one forward, and C… |
| 26 | 2026-10-14 | 389 | judgment | `src/settings/store.rs` | settings refuse unknown fields; a bad file stops the start and is never overwritten | settings refuse unknown fields; a bad settings file stops the start an… |
| 27 | 2026-11-24 | 697 | restates code | `src/app/refused.rs` | settings stay strict: a newer version's file stops an older one, naming the field (the advisor's word) | a start that fails shows its error in the system's dialog, which a use… |
| 28 | 2026-10-14 | 1,152 | restates code | `src/settings/window/appearance.rs`, `src/settings/window/appearance/cards.rs` | none | Appearance shows every built-in theme as Ely's `RadioCard` in a `Simpl… |
| 29 | 2026-10-14 | 660 | restates code | `src/settings/window/general.rs`, `src/keymap.rs` | none | Terminal shows the shell and where sessions start, which a General pag… |
| 30 | 2026-10-14 | 800 | restates code | `src/blur.rs`, `src/themes/chrome.rs` | none | the main window lets the desktop through while Background opacity is u… |
| 31 | 2026-11-03 | 750 | restates code | `src/workspace/wallpaper.rs` | none | Background image paints where Picture scope says: the terminal's colum… |
| 32 | 2026-11-03 | 1,067 | restates code | `src/settings/picture.rs`, `src/workspace/wallpaper.rs` | none | the picture's size, position and repeat are CSS's, kept as strings and… |
| 33 | 2026-11-03 | 972 | restates code | `src/settings/color.rs`, `src/workspace/wallpaper.rs` | none | a gradient may paint over the picture, as CSS's `linear-gradient` with… |
| 34 | 2026-11-10 | 2,650 | restates code | `src/settings/mask.rs`, `src/workspace/wallpaper/mask.rs` | none | a picture may fade by `background_image_opacity`, 0 to 1, and by a mas… |
| 35 | 2026-10-15 | 873 | superseded -> #182 | - | none | on Wayland the window asks for `ext_background_effect_v1` beside gpui'… |
| 36 | 2026-10-15 | 925 | restates code | `src/blur/x11.rs`, `src/blur.rs` | accepted limit: gpui's org_kde_kwin_blur on KDE's Wayland covers the resize margin too; superseded in part -> #182 | on a client-drawn window, so on Linux, Ely's `ResizeBorder` paints its… |
| 37 | 2026-10-15 | 1,484 | restates code | `src/menus.rs` | none | the macOS menu bar is the PRD's: ELYTerminal (Settings…, Quit), Shell … |
| 38 | 2026-10-15 | 1,964 | superseded -> #74 | - | cancel stale queued runs before a new runner registers, or it runs every one | CI ran on self-hosted Gitea runners until v0.1.7, each job with what i… |
| 39 | 2026-10-15 | 479 | restates code | `src/blur/macos.rs` | none | on macOS 27 gpui's `Blurred` gives its NSVisualEffectView the `Selecti… |
| 40 | 2026-10-15 | 569 | restates code | `assets/icons`, `examples/icons.rs` | none | the icon is drawn by hand in SVG, flat, so one figure serves both form… |
| 41 | 2026-10-15 | 561 | restates code | `.github/workflows/release.yml`, `scripts/release-asset.sh` | none | a release is a GitHub release tagged `vVERSION` with a build for each … |
| 42 | 2026-10-15 | 526 | restates code | `build.rs`, `src/main.rs` | none | on Windows a release build is a GUI program, so no console window open… |
| 43 | 2026-10-15 | 328 | superseded -> #95 | - | none | the Linux tarball built on Debian 12, in `rust:1.95.0-bookworm`, until… |
| 44 | 2026-10-15 | 547 | restates code | `Cargo.toml` | none | on Windows gpui answers the system's hit test from the last frame: und… |
| 45 | 2026-10-15 | 840 | judgment | `.github/workflows/release.yml`, `scripts/mac-app.sh` | dispatch Release only once the draft holds the Windows and Linux builds | a release's macOS disk image comes from the Release workflow, dispatch… |
| 46 | 2026-10-15 | 1,400 | restates code | `src/themes/omarchy.rs` | none | on Omarchy 4 (Linux) ELYTerminal follows the system's theme. Omarchy r… |
| 47 | 2026-10-16 | 695 | restates code | `src/blur/wayland.rs` | none | on Hyprland 0.56 a window blurs only while Hyprland's own `decoration:… |
| 48 | 2026-10-16 | 2,707 | restates code | `src/term/herdr.rs`, `src/term/herdr/unix.rs`, `src/term/herdr/windows.rs` | none | herdr 0.9 keeps its panes' OSC 7 and writes only a title, notification… |
| 49 | 2026-10-16 | 1,359 | restates code | `src/app.rs` | superseded in part -> #112 (place kept) and #190 (cells win over the kept size) | the main window opens at the size it was left at, which the owner aske… |
| 50 | 2026-10-16 | 1,576 | restates code | `src/workspace/widths.rs` | none | the sessions and right columns resize by a drag on their border toward… |
| 51 | 2026-10-16 | 3,571 | restates code | `src/term/marks.rs`, `assets/shell-integration` | none | prompts and commands carry OSC 133 marks, which the owner asked for, r… |
| 52 | 2026-10-16 | 2,485 | restates code | `src/term/prompts.rs`, `src/term/tap.rs` | none | the view jumps between prompts, which the owner asked for, as Ghostty … |
| 53 | 2026-10-17 | 1,565 | restates code | `src/term/status.rs` | none | programs say what they are doing through OSC 7501, revision 0.4 of the… |
| 54 | 2026-10-17 | 1,776 | restates code | `src/term/notify.rs`, `src/term/reports.rs` | none | programs ask for notifications through OSC 9, 777 and 99 and report pr… |
| 55 | 2026-10-17 | 998 | restates code | `src/term/herdr.rs` | none | inside herdr, which passes no OSC 7501 on, herdr's agents are the sess… |
| 56 | 2026-10-17 | 2,570 | restates code | `src/sessions/orb.rs`, `src/sessions.rs` | none | a session's row shows its status, which the owner asked for: one mark … |
| 57 | 2026-10-17 | 3,270 | restates code | `src/term/reports.rs`, `src/app.rs` | accepted limit: on Linux gpui closes and replaces no notification, so close and w pass by | a session posts system notifications through gpui's, which the owner a… |
| 58 | 2026-10-18 | 2,320 | restates code | `src/term/keys.rs`, `src/term/win32.rs`, `src/term/mac.rs` | accepted limit: on Linux a key's own character cannot be found; Shift with a symbol goes as the symbol | herdr's shortcuts, which a user found dead, as kitty and Ghostty send … |
| 59 | 2026-10-18 | 1,253 | restates code | `src/term/pointer.rs`, `src/term/herdr.rs` | none | inside herdr, herdr opens its panes' links, as the owner's Cmd-press a… |
| 60 | 2026-10-18 | 4,727 | restates code | `src/pet.rs`, `src/pet/rig.rs`, `src/pet/look.rs` | superseded in part -> #61 (mood from the shown session alone) | Ely peeks over the main window's top edge, which the owner asked for a… |
| 61 | 2026-11-16 | 607 | restates code | `src/pet/look.rs`, `src/pet.rs` | none | Ely follows the session shown, not the sessions: her mood comes from t… |
| 62 | 2026-10-19 | 1,979 | restates code | `src/pet/stand.rs`, `src/pet.rs` | none | Ely stands inside the main window, her bottom on its pane's bottom edg… |
| 63 | 2026-10-19 | 978 | restates code | `src/pet/macos.rs` | none | Ely's window shows nothing but her, which the owner asked for after a … |
| 64 | 2026-10-19 | 1,192 | restates code | `src/pet.rs`, `src/pet/macos.rs`, `src/pet/windows.rs`, `src/pet/x11.rs` | none | a drag moves Ely along the edge she stands on, which the owner asked f… |
| 65 | 2026-10-19 | 1,206 | restates code | `src/updates.rs`, `src/settings/window/general.rs` | superseded in part -> #74 (GitHub's API) and #181 (Update installs, no Download page) | Settings › Terminal checks for updates, which the owner asked for afte… |
| 66 | 2026-10-19 | 1,229 | restates code | `src/term/scrollbar.rs` | none | the terminal shows a scrollbar, which a user asked for in issue #2 aft… |
| 67 | 2026-10-19 | 1,913 | restates code | `src/term/click.rs` | none | a plain click on the line the shell reads moves its cursor there, whic… |
| 68 | 2026-10-19 | 1,689 | restates code | `src/term/drop.rs` | accepted limit: a drop after typing with no pointer move does nothing, left so by the owner | files dropped on the terminal type their paths, which a user asked for… |
| 69 | 2026-10-19 | 1,931 | restates code | `src/settings/mod.rs`, `src/term/fonts.rs`, `src/settings/window/appearance/glyphs.rs` | accepted limit: on Linux a fallback carries the next character of a cluster, left so by the owner | fallback fonts, which a user asked for after 0.1.6, since the Chinese … |
| 70 | 2026-10-19 | 632 | history | proof or report; `src/term/input.rs` | none | a user found the IME's candidate box jumping on Windows after 0.1.6. g… |
| 71 | 2026-10-19 | 589 | restates code | `src/pet/rig.rs` | none | Ely's shirt and back hair run on below the edge she holds, which a use… |
| 72 | 2026-10-19 | 1,285 | restates code | `src/workspace/rename.rs` | none | a double press on a session's row renames it, which a user asked for a… |
| 73 | 2026-10-19 | 1,377 | restates code | `src/blur/windows.rs` | none | on Windows 10 a blurred window's acrylic clears while the window moves… |
| 74 | 2026-10-20 | 748 | history | proof or report; `Cargo.toml`, `.github/workflows/ci.yml` | none | the repo moved from Gitea to GitHub, `ELY-Open-Source/ELYTerminal`, pu… |
| 75 | 2026-10-21 | 2,549 | restates code | `src/term/env.rs`, `src/term/shell.rs` | none | on Windows each session's environment is read from the registry as the… |
| 76 | 2026-10-21 | 1,003 | restates code | `src/term/input.rs`, `src/term/keys.rs` | superseded in part -> #77 (on by default on macOS) | natural text editing on macOS, which a user offered in PR #8: a switch… |
| 77 | 2026-11-24 | 700 | restates code | `src/settings/mod.rs`, `src/term/keys.rs` | none | natural text editing is on by default on macOS, which a user asked for… |
| 78 | 2026-10-22 | 2,353 | restates code | `src/term/shell.rs`, `assets/shell-integration/wsl/elyterminal.sh`, `src/git/wsl.rs` | none | on Windows a session whose Shell is `wsl` follows its folder, which a … |
| 79 | 2026-10-22 | 1,425 | restates code | `src/sessions/menu.rs`, `src/workspace/reorder.rs`, `src/workspace/session.rs` | none | a right press on a session's row opens Ely's `ContextMenu` at the poin… |
| 80 | 2026-10-22 | 622 | restates code | `src/term/reports.rs` | none | a command's end posts its notification only once the command ran 5 sec… |
| 81 | 2026-10-24 | 938 | restates code | `src/term/tap.rs`, `Cargo.toml` | none | on Windows output reaches the grid as the program writes it, which a u… |
| 82 | 2026-10-24 | 1,258 | restates code | `src/term/shell.rs`, `assets/shell-integration/bash/elyterminal.bash` | none | Git for Windows' bash follows its folder, which a user asked for in is… |
| 83 | 2026-10-24 | 6,480 | restates code | `src/term/status.rs`, `src/term/tap/holder.rs`, `src/term/unix/process.rs` | accepted limit: a shell behind a relay (ssh, mosh, containers) keeps what its own group reported | a program's OSC 7501 records outlive the prompt marks a running progra… |
| 84 | 2026-10-24 | 2,585 | restates code | `Cargo.toml` | none | an erase, insert or delete that splits a wide character clears all of … |
| 85 | 2026-10-24 | 1,206 | restates code | `src/term/input.rs`, `src/term/mac.rs` | none | on macOS the Option keys Option as Alt claims go as Alt while an input… |
| 86 | 2026-10-24 | 770 | restates code | `src/term/input.rs` | none | a dead key waits for the key after it, as the keyboard layout asks and… |
| 87 | 2026-10-24 | 1,285 | restates code | `src/term/keys.rs`, `src/term/win32.rs`, `src/term/reset.rs` | none | Backspace and Left reach omp on Windows in either keyboard mode it pic… |
| 88 | 2026-10-24 | 3,537 | restates code | `vendor/xim-ctext`, `tests/ime.rs` | exit condition: vendor/xim-ctext goes once zed-xim takes a released decoder that reads as libX11 does | input methods compose and commit on Linux X11 in every set libX11 writ… |
| 89 | 2026-10-24 | 3,479 | restates code | `src/term/wheel.rs` | none | on Windows a wheel notch scrolls the lines Windows sets, which a user … |
| 90 | 2026-10-24 | 2,038 | restates code | `src/pet/wayland.rs` | accepted limit: a window kept above an active terminal lies under Ely where the two meet | on Wayland Ely shows only while the main window is active, which a use… |
| 91 | 2026-10-24 | 943 | superseded -> #197 | - | none | Settings › Terminal turns off either half of what a drag and a right p… |
| 92 | 2026-10-24 | 1,467 | restates code | `Cargo.toml` | none | Amend last commit reads on one line at any width the Git panel takes, … |
| 93 | 2026-10-24 | 2,422 | restates code | `src/i18n.rs`, `src/i18n/en.rs`, `src/i18n/zh.rs` | none | the interface speaks English or Simplified Chinese, which a user asked… |
| 94 | 2026-10-24 | 2,099 | restates code | `src/term/shell.rs`, `src/settings/window/general.rs`, `src/settings/program.rs` | rejected: Shell takes no arguments; Folder and WSL's home answer its cases | Start in knows WSL's own home and takes a folder of the user's, which … |
| 95 | 2026-10-24 | 2,165 | restates code | `scripts/linux-tar.sh`, `scripts/linux-deb.sh`, `scripts/linux-rpm.sh`, `scripts/linux-appimage.sh`, `.github/workflows/linux-packages.yml` | none | Linux packages, which a user offered in PR #16: a DEB, an RPM and an A… |
| 96 | 2026-10-24 | 1,792 | restates code | `Cargo.toml` | none | a maximized window on Linux takes every press, the right column's Git … |
| 97 | 2026-10-24 | 1,710 | restates code | `src/updates.rs` | none | each update notification opens its own release's page, as T56 asked, w… |
| 98 | 2026-10-28 | 1,156 | restates code | `Cargo.toml` | exit condition: the gpui-pre-windows fallback-face patch goes once gpui-pre draws a fallback run with its served face | on Windows a fallback font's italic draws its own glyphs, which a user… |
| 99 | 2026-10-28 | 1,455 | restates code | `src/term/graphics.rs`, `Cargo.toml` | rejected: a fork of vte, not Unicode placeholders in the tap, carries APC | kitty graphics commands reach ELYTerminal at the cursor, the first ste… |
| 100 | 2026-10-28 | 3,270 | restates code | `src/term/graphics/load.rs`, `src/term/graphics/media.rs`, `src/term/graphics/store.rs`, `src/term/graphics/command.rs` | none | kitty graphics images are transmitted as kitty's spec and Ghostty 1.4 … |
| 101 | 2026-10-29 | 1,163 | history | proof or report; `src/term/keys.rs`, `src/term/win32.rs` | none | Shift+Enter makes a new line in codex and Claude Code on macOS, Window… |
| 102 | 2026-10-29 | 4,293 | restates code | `src/term/graphics/place.rs`, `src/term/graphics/put.rs`, `src/term/graphics/draw.rs` | none | kitty graphics placements show on the grid, the third step of Ghostty … |
| 103 | 2026-10-29 | 2,368 | restates code | `src/term/graphics/unicode.rs`, `src/term/graphics/relate.rs` | none | kitty graphics' Unicode placeholders and relative placements, the four… |
| 104 | 2026-10-29 | 1,790 | restates code | `src/term/graphics/animate.rs`, `src/term/graphics/frames.rs` | none | kitty graphics animation, the fifth step of Ghostty 1.4's kitty graphi… |
| 105 | 2026-10-29 | 1,112 | restates code | `src/term/graphics/load.rs`, `Cargo.toml` | none | kitty graphics payloads arrive in bulk and decode through SIMD, as Gho… |
| 106 | 2026-10-29 | 1,044 | restates code | `src/term/graphics/draw.rs`, `src/term/view.rs` | none | a hidden session gives its images' textures back, as Ghostty 1.4's bac… |
| 107 | 2026-10-29 | 5,601 | restates code | `src/term/clipboard.rs`, `src/term/clipboard/write.rs`, `src/term/clipboard/mime.rs`, `src/term/clipboard/serve.rs`, `src/term/clipboard/prompt.rs`, `src/term/clipboard/session.rs` | none | programs read and write the clipboard through kitty's clipboard protoc… |
| 108 | 2026-10-29 | 2,265 | restates code | `src/term/view/events.rs`, `Cargo.toml` | none | idle history is packed small and unpacked on demand, on macOS, Windows… |
| 109 | 2026-10-29 | 2,148 | restates code | `src/term/tap.rs`, `Cargo.toml` | rejected: whole-buffer reads in the tap; the 2 KB read leaves room for a mark's rewrite | plain ASCII is measured through the tap and the parser and goes throug… |
| 110 | 2026-10-29 | 1,792 | history | proof or report; `Cargo.toml` | none | on Linux gpui's wgpu draws text crisp at 125% and 150% and without tea… |
| 111 | 2026-10-28 | 1,546 | restates code | `src/themes/custom.rs`, `src/settings/window/appearance/custom.rs`, `src/workspace/wallpaper.rs` | none | themes of the user's own and a background image, which a user asked fo… |
| 112 | 2026-10-28 | 1,863 | restates code | `src/app.rs` | accepted limit: X11 opens a place kept on a monitor that left on a monitor left, not centered | the main window opens on the display and at the place it was left, whi… |
| 113 | 2026-10-28 | 969 | history | proof or report; `src/term/input.rs` | none | issue #29, Shift typing lowercase and Ctrl-Shift bindings missing on n… |
| 114 | 2026-10-30 | 3,587 | restates code | `src/files.rs`, `src/files/list.rs`, `src/files/marks.rs` | rejected: Files polls, not a file watcher (Windows holds watched folders, WSL shares send no changes) | Files follows its open folders while it shows, which a user asked for … |
| 115 | 2026-10-30 | 2,892 | restates code | `src/term/marks.rs`, `src/term/shell/cmd.rs`, `src/term/tap/folder.rs` | none | a command's start clears the last command's failure, and a cmd marks i… |
| 116 | 2026-10-30 | 1,489 | restates code | `src/interface.rs`, `src/settings/window/appearance/interface.rs` | none | the interface's font, which a user asked for in issue #41 as ely-mark … |
| 117 | 2026-10-30 | 2,092 | restates code | `src/explorer.rs`, `src/settings/window/explorer.rs`, `src/app/args.rs` | none | on Windows, Settings › Terminal › Explorer menu adds or removes Open i… |
| 118 | 2026-10-30 | 1,628 | restates code | `scripts/package-managers.sh`, `packaging/homebrew`, `packaging/winget` | the guides never advise turning protection off for a Defender false positive | Homebrew and winget install ELYTerminal, which users asked for in issu… |
| 119 | 2026-10-30 | 778 | restates code | `src/term/view/events.rs`, `Cargo.toml` | none | a program asking a cell's size in pixels, CSI 16 t, is answered `CSI 6… |
| 120 | 2026-10-30 | 3,788 | restates code | `src/term/prompts/resize.rs`, `assets/shell-integration/zsh/.zshenv` | rejected: prompt marks through zle-line-init and reset-prompt, tried and dropped after four reviews | zsh's prompt drawn again on a resize leaves no copy in the history, wh… |
| 121 | 2026-10-29 | 1,170 | restates code | `assets/shell-integration/pwsh/elyterminal.ps1` | none | on Windows PowerShell's `cd` takes Git Bash's drive paths, which a use… |
| 122 | 2026-10-29 | 2,263 | restates code | `src/blur.rs`, `src/blur/windows.rs`, `src/settings/window/appearance.rs` | none | on Windows 11 the blur may be Mica or Mica Alt beside Acrylic, which a… |
| 123 | 2026-10-29 | 4,179 | restates code | `Cargo.toml` | accepted limit: a forwarder that switches layout with no mask leaves the group where the last mask put it | on Wayland a modifier's key counts though no mask follows it, which is… |
| 124 | 2026-10-28 | 800 | restates code | `src/files/menu.rs` | superseded in part -> #197 (the menu no longer waits on Files menu) | a right press on a Files name opens a menu, which a user asked for in … |
| 125 | 2026-10-28 | 1,292 | restates code | `vendor/conpty`, `build.rs`, `src/term/pty.rs` | rejected: no mouse reports guessed on the alternate screen when no mode was heard | on Windows every session runs on Microsoft's OpenConsole, which zcg's … |
| 126 | 2026-11-24 | 1,099 | judgment | `vendor/conpty`, `vendor/conpty/README.md` | stay on ConPTY 1.24 until microsoft/terminal#19621 closes | `vendor/conpty` goes back to NuGet's 1.24.261001001 for both architect… |
| 127 | 2026-10-28 | 700 | restates code | `src/term/paint.rs`, `src/term/frame.rs` | accepted limit: a syllable wider than its cells overlaps the next, the owner's choice | a row shapes each stretch of one foreground color apart, its runs made… |
| 128 | 2026-11-02 | 1,030 | restates code | `Cargo.toml` | none | closing a window on a Mac with a Touch Bar no longer aborts, which a u… |
| 129 | 2026-11-02 | 943 | restates code | `src/term/fonts.rs`, `src/settings/mod.rs` | none | the terminal's text takes a weight, which a user asked for in issue #6… |
| 130 | 2026-11-02 | 1,320 | restates code | `src/term/fonts.rs`, `src/term/paint/glyphs.rs` | none | CJK characters may draw in a font of their own, which a user asked for… |
| 131 | 2026-11-02 | 1,516 | restates code | `src/app.rs`, `src/settings/window/appearance.rs` | none | glyphs antialias in grayscale unless Subpixel is chosen, which a user … |
| 132 | 2026-11-02 | 1,349 | restates code | `src/term/view/glide.rs` | glide is on by default at the owner's word, though other terminals never glide | the cursor glides to its new cell, which xiaoyangtao55 offered in PR #… |
| 133 | 2026-11-02 | 870 | restates code | `src/app/args.rs` | rejected: no WT_SESSION rule; with no folder, Start in decides on every system | the folder argument also follows `--working-directory`, `-d` or `--sta… |
| 134 | 2026-11-02 | 2,399 | restates code | `src/profiles.rs`, `src/profiles/windows.rs`, `src/settings/profiles.rs`, `src/settings/window/general/profiles.rs` | none | profiles, as Windows Terminal's, which a user asked for in issue #55 a… |
| 135 | 2026-11-01 | 1,433 | restates code | `src/workspace/panel.rs`, `src/workspace/folder.rs` | superseded in part -> #197 (the row no longer waits on Files menu) | a right press on the Files tab, while Files menu is on, reveals a row … |
| 136 | 2026-11-03 | 719 | restates code | `website/vite.config.js`, `website/version.js`, `.github/workflows/website.yml` | none | the site's transcript shows the version `cargo run` compiles, which th… |
| 137 | 2026-10-28 | 447 | restates code | `scripts/release-asset.sh`, `website/src` | none | the website links each system's download to GitHub's `releases/latest/… |
| 138 | 2026-11-02 | 1,506 | restates code | `src/term/drop.rs`, `src/workspace/events.rs` | none | a file or folder dragged from Files onto the terminal types its path a… |
| 139 | 2026-11-05 | 535 | restates code | `src/settings/mod.rs`, `src/blur.rs` | none | Background opacity runs from 0 to 100%, which zcg asked for in issue #… |
| 140 | 2026-11-05 | 957 | restates code | `src/term/wheel.rs` | none | on Windows a wheel notch sends one report to a program that tracks the… |
| 141 | 2026-11-24 | 747 | restates code | `src/pet/x11.rs`, `Cargo.toml` | none | on X11 Ely hides with a minimized main window under GNOME, which a use… |
| 142 | 2026-11-24 | 558 | restates code | `src/term/paint/edges.rs`, `src/term/frame.rs` | none | the bottom row's ground runs past its cells to the terminal's bottom e… |
| 143 | 2026-11-24 | 1,750 | restates code | `src/files/remote.rs`, `src/term/ssh.rs` | none | Files follows a folder on another host over ssh, which a user asked fo… |
| 144 | 2026-11-24 | 989 | restates code | `src/workspace/rename.rs`, `src/sessions/menu.rs` | none | Rename session joins a row's menu and the terminal's title opens a men… |
| 145 | 2026-11-24 | 758 | restates code | `src/workspace/panes.rs` | none | split panes draw no line between their borders, which a user asked for… |
| 146 | 2026-11-24 | 1,033 | restates code | `src/defterm.rs`, `src/app.rs` | none | a session Windows hands over brings its window to the front, which a u… |
| 147 | 2026-11-24 | 741 | restates code | `src/workspace.rs` | accepted limit: off macOS, with F11 unbound, no press leaves full screen | full screen draws no title bar, on every system, which a user asked fo… |
| 148 | 2026-11-24 | 1,422 | restates code | `src/explorer.rs`, `src/app/args.rs`, `packaging/windows/installer.nsi` | none | `elyterminal .` typed in Explorer's address bar opens a session in tha… |
| 149 | 2026-11-24 | 883 | restates code | `src/settings/program.rs` | none | on Windows Shell and a profile's program refuse a program that opens a… |
| 150 | 2026-11-24 | 743 | restates code | `src/workspace/wallpaper.rs` | none | Picture scope's window covers the title bar too, which a user asked fo… |
| 151 | 2026-11-24 | 474 | restates code | `src/term/wheel.rs`, `src/term/zoom.rs` | none | Ctrl with the wheel zooms the terminal's font, which a user asked for … |
| 152 | 2026-11-05 | 707 | restates code | `src/term/pointer/copy.rs` | none | on Windows a paste of a clipboard with no text sends an empty brackete… |
| 153 | 2026-11-05 | 918 | restates code | `Cargo.toml` | none | on Windows typing over the terminal hides the mouse pointer until it m… |
| 154 | 2026-11-05 | 768 | restates code | `src/term/pointer.rs`, `src/term/pointer/copy.rs` | none | a right press copies the selection and clears it, or pastes when nothi… |
| 155 | 2026-11-05 | 1,059 | restates code | `src/term/links.rs`, `src/term/pointer.rs` | none | the link under the pointer is underlined, as kitty and Windows Termina… |
| 156 | 2026-11-05 | 656 | restates code | `.github/workflows/ci.yml` | none | CI builds and tests Windows ARM64 on GitHub's hosted `windows-11-arm` … |
| 157 | 2026-11-06 | 816 | restates code | `src/term/paint.rs`, `src/term/boxes.rs` | none | the line thickness of underlines and box drawing, a fourteenth of the … |
| 158 | 2026-11-10 | 824 | history | proof or report; `src/term/paint.rs` | none | issue #66, a black block after a typed space on Windows under a light … |
| 159 | 2026-11-10 | 863 | restates code | `src/term/clear.rs` | none | Clear, which a user asked for in issue #82 as Cmd-K: Cmd-K on macOS, C… |
| 160 | 2026-11-10 | 570 | restates code | `src/workspace/widths.rs` | none | off macOS the right column draws no narrower than 240 px, which issue … |
| 161 | 2026-11-10 | 196 | restates code | `src/profiles.rs` | none | the menu beside + always shows and ends with Choose folder for a new s… |
| 162 | 2026-11-10 | 1,310 | restates code | `src/keymap.rs`, `src/keymap/table.rs`, `src/settings/window/shortcuts.rs` | superseded in part -> #179 (a chosen key takes an own key, no stop) | every shortcut may be changed, which the owner asked for. `src/keymap.… |
| 163 | 2026-11-10 | 1,506 | restates code | `src/pet/wayland.rs`, `src/pet/stand.rs` | none | on KWin's Wayland a window moves without Ely's twitch or stutter, whic… |
| 164 | 2026-11-10 | 1,639 | restates code | `src/control.rs`, `src/workspace/control.rs`, `src/term/control.rs` | none | the command line reads and types into a running ELYTerminal, which a u… |
| 165 | 2026-11-10 | 1,087 | restates code | `scripts/windows-installer.ps1`, `packaging/windows/installer.nsi` | none | an NSIS installer for Windows, which a user asked for in issue #87: `s… |
| 166 | 2026-11-10 | 332 | restates code | `.github/workflows/ci.yml` | none | CI's Windows job runs on either of the owner's Windows PCs, label `win… |
| 167 | 2026-11-10 | 728 | restates code | `src/keymap/table.rs` | none | on Windows Ctrl-Insert copies and Shift-Insert pastes, Windows' own ke… |
| 168 | 2026-11-10 | 850 | restates code | `src/term/env.rs`, `src/term/pty.rs` | rejected: no KITTY_WINDOW_ID; programs ask kitty graphics by a=q | each session's environment names the terminal, `TERM_PROGRAM=elytermin… |
| 169 | 2026-11-10 | 618 | restates code | `src/term/shell/windows_tests.rs` | none | two Windows tests, `cd_takes_git_bash_s_drive_paths` and `only_a_bare_… |
| 170 | 2026-11-14 | 665 | restates code | `src/term/pointer.rs` | none | a selection drag past the grid's top or bottom scrolls the history and… |
| 171 | 2026-11-14 | 598 | restates code | `src/app/args.rs`, `src/term/unix.rs` | none | `elyterminal [-d FOLDER] -e PROGRAM [ARG...]` runs the program as the … |
| 172 | 2026-11-14 | 283 | restates code | `src/keymap/table.rs`, `src/menus.rs` | none | Toggle Full Screen, F11 off macOS and Ctrl-Cmd-F on macOS, which a use… |
| 173 | 2026-11-14 | 539 | restates code | `src/term/pointer/guard.rs` | none | a paste of more than one line asks first, which a user asked for in is… |
| 174 | 2026-11-14 | 755 | restates code | `src/term/busy.rs`, `src/workspace/leave.rs` | accepted limit: macOS's Dock Quit and a logout go unasked; gpui offers no veto | a close that would end a running program asks first, which a user aske… |
| 175 | 2026-11-14 | 781 | restates code | `src/workspace/panes.rs`, `src/sessions/panes.rs` | none | split panes inside a session, which a user asked for in issue #96, as … |
| 176 | 2026-11-14 | 2,668 | restates code | `src/defterm.rs`, `src/defterm/com.rs`, `src/settings/window/defterm.rs` | accepted limit: Windows' own Settings list packaged terminals alone, so a zip cannot appear there | on Windows ELYTerminal can be the default terminal, which a user asked… |
| 177 | 2026-11-15 | 610 | restates code | `src/term/pointer.rs` | none | a wheel or trackpad scroll during a selection drag carries the selecti… |
| 178 | 2026-11-15 | 892 | restates code | `src/term/shell.rs`, `assets/shell-integration/fish/vendor_conf.d/elyterminal.fish` | none | MSYS2's fish on Windows loads its integration and its folder reaches F… |
| 179 | 2026-11-15 | 517 | restates code | `src/keymap.rs` | none | a key the settings give one command takes it from another command's ow… |
| 180 | 2026-11-15 | 863 | restates code | `Cargo.toml` | none | 0.2.5 stopped at its first frame on Wayland, `RefCell already borrowed… |
| 181 | 2026-11-18 | 1,901 | restates code | `src/keymap.rs`, `src/term/paint/edges.rs`, `src/sessions/panes.rs`, `src/workspace/panes.rs`, `src/workspace/groups.rs`, `src/workspace/restore.rs`, `src/updates.rs`, `src/updates/install.rs`, `src/pet.rs` | none | 0.2.6's work, in TASKS.md section 48. #102: measured on Windows at 100… |
| 182 | 2026-11-29 | 1,364 | restates code | `src/blur/wayland.rs`, `src/keymap.rs`, `Cargo.toml` | none | gpui-pre 0.3.14 blurs a Wayland window itself: its `update_window` tak… |
| 183 | 2026-11-29 | 4,056 | restates code | `src/term/prompts.rs`, `src/term/tap/holder.rs`, `src/term/reset.rs` | accepted limit: fish's D read while a dead job's group holds the terminal resets nothing | the end of a command the session's own shell ran resets the input mode… |
| 184 | 2026-11-29 | 2,208 | restates code | `src/term/scrollbar.rs` | accepted limit: the thumb errs thin until the next move after a non-mouse event | the scrollbar's thumb rests thin, a third of Ely's thickness, 2 px, 2 … |
| 185 | 2026-11-29 | 2,312 | restates code | `src/workspace/commands.rs`, `src/keymap.rs` | rejected: Ely's OverflowMenu for commands; its menus do not scroll, so the palette is Ely's CommandPalette | a Commands palette, which a user asked for in issue #132 for newcomers… |
| 186 | 2026-11-29 | 1,944 | restates code | `scripts/linux-deb.sh`, `src/app/args.rs` | accepted limit: -e words must be UTF-8, where Debian's policy would pass any bytes | ELYTerminal can be a Linux desktop's default terminal, which a user as… |
| 187 | 2026-11-29 | 615 | restates code | `src/workspace/commands.rs`, `src/settings/window/shortcuts.rs` | none | a command may stand as a button of its own, which #132's comment asked… |
| 188 | 2026-12-02 | 736 | restates code | `src/workspace/commands.rs`, `src/workspace/widths.rs` | none | the Commands button stands first at the sessions column's foot, ahead … |
| 189 | 2026-12-02 | 670 | restates code | `Cargo.toml`, `rust-toolchain.toml` | rejected: Ely's two vendored gpui patches (deferred-layer hitboxes, Windows pointer exit) are not carried | gpui-pre 0.3.15 and Rust 1.100, which its macros' `str::trim_prefix` n… |
| 190 | 2026-12-02 | 2,028 | restates code | `src/app/cells.rs`, `src/settings/cells.rs` | none | the main window may open at a count of cells, which a user asked for i… |
| 191 | 2026-12-02 | 774 | restates code | `src/sessions.rs`, `src/workspace/reorder.rs` | none | a middle press on a session's row closes it as its × does, close asked… |
| 192 | 2026-12-02 | 655 | restates code | `src/term/paint/edges.rs`, `src/settings/mod.rs` | rejected: no extend-always, which would bring #118's streaks back | Settings › Appearance › Extend background to edges, `extend_padding_ba… |
| 193 | 2026-12-02 | 1,413 | restates code | `src/settings/snippets.rs`, `src/settings/window/general/snippets.rs`, `src/workspace/commands.rs` | accepted limit: a key released before gpui presents the scrolled frame can run a snippet the screen shows out of view | snippets, which a user asked for in issue #138: `snippets` in the sett… |
| 194 | 2026-12-02 | 1,604 | restates code | `src/workspace/switch.rs` | none | Switch session, which a user asked for in issue #139 to jump between s… |
| 195 | 2026-12-02 | 2,204 | restates code | `src/pet/stand.rs`, `src/pet.rs`, `src/workspace/commands.rs` | rejected: passing presses through Ely's clear pixels, weighed and left | on the bottom edge Ely stands over the terminal's column alone, which … |
| 196 | 2026-12-03 | 1,624 | restates code | `src/settings/lines.rs`, `src/workspace/restore.rs` | accepted limit: a path or font named with a line break can no longer be set | a value a one-line field shows holds no line break, which T265's revie… |
| 197 | 2026-12-03 | 869 | restates code | `src/settings/store.rs`, `src/settings/mod.rs` | settings stay as few as can be (the owner's word) | the settings `drag_sessions`, `session_menu` and `files_menu` are gone… |
| 198 | 2026-12-03 | 1,018 | restates code | `src/settings/window.rs`, `src/settings/window/general.rs`, `src/settings/window/appearance.rs` | the settings window stays as simple as can be: common rows, the rest under Advanced (the owner's word) | the settings window holds three pages, General, Appearance and Shortcu… |

Totals: restates code 182 entries, 254,096 bytes; history 6 entries, 6,128 bytes; superseded 4 entries, 4,108 bytes; judgment 6 entries, 2,630 bytes. Residue: 53 lines, 4,315 bytes, the text conditions B and C test.
