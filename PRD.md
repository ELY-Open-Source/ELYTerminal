# ELYTerminal PRD

A terminal for macOS, Windows and Linux. Rust, GPUI, Ely components. It draws a terminal as well as Ghostty does, shows every setting on screen, and makes no noise.

Chapters run in build order. `TASKS.md` follows them line by line.

## 1. Product

- One window. Sessions on the left, the terminal in the middle, Git or Files on the right.
- Every setting has a control in the settings window. No setting lives only in a file.
- Silent: no sound, no bell, no notifications but a session's and a newer release's, below, no telemetry, no tips, no onboarding. The one call out is the update check and the update's download the owner asked for, the check a switch in Settings › General.
- Clean: no subtitle, no tagline, no logging options, no status bar, no badges that do not carry state.
- Built-in themes, each shown as a small preview, Catppuccin among them, and themes of the user's own, each made from Ely Dark and never over a built-in one. A theme colors the terminal and the chrome.
- The window background blurs on macOS, Windows, Wayland and X11.

## 2. Foundation

- One binary crate, `elyterminal`, edition 2024, Rust 1.100.
- Ely from github.com/ELY-Open-Source by pinned rev. gpui, gpui_platform from crates.io's `gpui` and `gpui_platform`, Zed's own, at the exact version Ely pins.
- `alacritty_terminal` 0.26 for the grid, the parser and the pseudo-terminal, as Ely uses it, taken from the org's fork, and `vte` 0.15 from the org's fork, for what the terminal adds below: kitty graphics at the cursor, mode 5522, idle history packed small, printable text in runs. gpui's platform crates for macOS, Windows and Linux come from the org's forks where a fix or a whole clipboard needs them.
- Logs through `log` to stderr, `RUST_LOG` sets the level. No log setting in the app.
- CI on GitHub Actions: macOS builds, tests and lints; Ubuntu and Windows build and test.
- Repo `ELY-Open-Source/ELYTerminal` on GitHub, public; it lived on git.zacharyzhang.com until v0.1.7. No credential in any file or commit.
- The README and the guides, install, features, keys and develop, in English and in Chinese, each true to the code.

## 3. Settings model and storage

- One JSON file, `settings.json`, in the platform config folder (`dirs::config_dir()/ELYTerminal`).
- When a folder named `data` lies beside the executable's real path (beside `ELYTerminal.app` on macOS; not beside a Linux `.AppImage`), ELYTerminal keeps `settings.json`, saved sessions and the shell-integration scripts there instead of in the platform config and data folders, while the control door's file stays in the platform config folder and the update download cache stays in the platform cache folder; the app never creates `data` (removing it while running fails a save naming the folder) and takes no setting or flag for it.
- Every field has a default. A missing file means defaults. A missing field means its default.
- A file that does not parse, or a value out of range, stops the start with an error naming the file and the field, shown in the system's dialog, with Quit and Open settings file, which opens `settings.json` in the system's default app while keeping the dialog up; a field a newer version wrote is named so. The app never overwrites a file it could not read.
- Writes go to a temp file in the same folder, then rename. One writer: the app's settings entity.
- Fields: see chapter 10.

## 4. Themes

- Built in: Ely Dark, Ely Light, Catppuccin Mocha, Catppuccin Macchiato, Catppuccin Frappé, Catppuccin Latte, Tokyo Night, Dracula, Nord, Gruvbox Dark, Rosé Pine, Solarized Light, One Light, Kanagawa Wave.
- A theme holds background, foreground, cursor, cursor text, selection background and foreground, and the 16 ANSI colors. Values come from the theme's upstream files (iTerm2-Color-Schemes' Ghostty export, or Ely's palette).
- A theme maps onto Ely's `Palette` through `Theme::set_palette`, so panels, inputs and lists wear the theme.
- Dark mode: one theme, or a second theme for when the system is dark.
- On Omarchy 4 (Linux), an Omarchy theme wears Omarchy's current theme and changes with each switch. It is the default where Omarchy runs; picking another theme stops following.

## 5. Terminal engine

Ghostty is the bar for what the terminal does, 1.4's kitty graphics, clipboard, scrollback and speed among it. ELYTerminal owns its engine on `alacritty_terminal`; Ely's `Terminal` is a gallery widget without mouse reporting, IME, kitty keys or style settings.

- PTY: alacritty's `tty` and event loop; on Windows, Microsoft's OpenConsole, bundled, so a program's mouse modes reach the terminal. The pty is wrapped so its reader passes bytes through an OSC scanner. The scanner reports the working directory and prompt marks. Output reaches the screen as the program writes it, with no key to bring it.
- Shell integration for zsh, bash, fish and PowerShell, injected at launch as Ghostty does: each prompt sends OSC 7 and a title. On Windows a Shell of `wsl` runs the distribution's bash, zsh or fish with that integration, and its folder reaches Files and Git as Windows names it, git running inside the distribution. Git for Windows' bash, its `sh` too, and MSYS2's fish report their folder as Windows names it. On Windows PowerShell's `cd` takes Git Bash's drive paths, `/e` as `E:\`, where no such path lies on the current drive. A shell without integration reports nothing, and the panels say so.
- Prompt marks, OSC 133: the shell integration marks where each prompt starts (A) and ends (B), where a command starts (C), and where it ends with its exit status (D), all but C on macOS's bash 3.2, which has no hook for it; the terminal reads any program's OSC 133. Cmd-Up and Cmd-Down, and Cmd-Shift-Up and Cmd-Shift-Down, on macOS, Ctrl-Shift-Up and Ctrl-Shift-Down elsewhere, scroll to the prompt before or after the view's top, as in Ghostty.
- Program status, OSC 7501 revision 0.4: each terminal keeps the records programs report (state, id, kind, progress, app, title, msg), checked as the spec checks them; a shell's new prompt drops working, blocked and idle records, while a prompt a running program marks itself, as omp does, keeps those it reported; a full reset drops them all; the terminal answers the support query with the states and kinds it takes.
- Progress, OSC 9;4: set, error, indeterminate and pause stand as the root record until a program reports OSC 7501, until a full reset.
- Notifications: OSC 9 (iTerm2), OSC 777 notify (rxvt) and OSC 99 (kitty: title and body in chunks, base64, ids, focus and report on activation, close, expiry, which ones live, and its query; `o` passes by, since a session posts only while unseen, below); ConEmu's other OSC 9 commands are no notifications.
- Inside herdr, which keeps its panes' OSC 7, the session's folder is that of herdr's focused pane, read from herdr's socket while herdr's client runs in the session, on macOS, Linux and Windows.
- Inside herdr, which passes no OSC 7501 on, herdr's agent states (idle, working, blocked, done) are the session's status records.
- Grid: each grapheme cluster on its own column, as Ghostty draws, a row shaped by runs of one color; colors (named, 256, truecolor, OSC 4/10/11/12), bold, dim, italic, underline (single, double, curly, dotted, dashed), strikethrough, inverse, hidden, wide characters, combining marks. An erase, insert or delete that splits a wide character, insert mode's typing and a character written over one half among them, clears all of it in the current ground, as xterm does.
- Box drawing (U+2500–U+257F), block elements (U+2580–U+259F) and powerline shapes (U+E0B0–U+E0B7) painted as geometry, so lines and segments join across cells.
- Fonts: JetBrains Mono by default, any installed font by choice, and fallback families tried in order for a character it lacks, a Chinese font after a Latin one among them, on Windows a fallback's italic drawn from its own face; Nerd Font icons the font lacks come from a bundled Nerd Font.
- Cursor: block, bar, underline, hollow block; blinking per setting and per DECSCUSR; hollow when the window is not focused.
- Keys: xterm encoding with modifiers, application cursor mode, Option as Alt on macOS, with an input method selected too, and natural text editing there when the setting is on: Option-Left and Option-Right go as ESC b and ESC f, Option-Backspace and Option-Delete as ESC DEL and ESC d, Command-Left and Command-Right as Ctrl-A and Ctrl-E, Command-Backspace and Command-Delete as Ctrl-U and Ctrl-K, as iTerm2's preset; the kitty keyboard protocol as the program sets its flags, so Shift+Enter makes a new line in codex and Claude Code on macOS, Windows and Linux; a key Shift makes a symbol of goes as its own key with Shift, the symbol its alternate, as Ghostty sends it, on macOS and Windows. On Windows keys go as win32-input-mode records while ConPTY asks, as Windows Terminal sends them. Keypad keys type their characters, as Ghostty's do with mode 1035 on by default.
- IME: marked text drawn at the cursor, on one line, a control in it as its picture; committed text sent to the program. A dead key waits for the key after it, as the keyboard layout asks and as Windows' console waits: under US-International a quote then `a` types `á`. On X11 the input method's compound text composes and commits in every set libX11 writes, Simplified and Traditional Chinese among them. On Wayland a modifier's key an input method forwards without its mask still counts, so Shift and Ctrl+Shift bindings hold under fcitx5.
- Mouse: select by character, word (double press) and line (triple press); Shift extends; mouse reporting (X10, normal, button, any; SGR and UTF-8); wheel scrolls back, or reports, or sends arrows on the alternate screen; on Windows a notch moves the lines Windows sets, a screen under one screen at a time, and elsewhere 3, while a program that tracks the mouse on Windows hears one report a notch; with Shift, which takes the wheel back from a program that tracks the mouse, a notch does what it does where nothing tracks it; with Ctrl a notch zooms the font a point, as Bigger and Smaller do.
- A selection dragged past the grid's top or bottom scrolls the history and keeps selecting, faster the farther the pointer goes, as Ghostty and Windows Terminal do; a wheel or trackpad scroll during the drag carries the selection with the view.
- Click to move: while the shell reads a line, as its OSC 133 marks say, a plain click on that line, past its prompt, moves the shell's cursor there, as Ghostty's `cursor-click-to-move`: a shell that takes clicks, as fish does, hears the click; others get arrow keys.
- Clipboard: copy, paste (bracketed when asked; a Copy key of Ctrl alone, Ctrl-C given to Copy among them, goes to the program while nothing is selected, as Windows Terminal's; on Windows, a clipboard holding files and no text pastes their paths as text, each kept literal for the session's shell and followed by a space, or gives no text when a path cannot be typed for that shell, while a clipboard with no usable text sends an empty bracketed paste when bracketed paste is on so a program reads an image itself), copy on select per setting, a right press that copies or pastes per setting, OSC 52 writes.
- While Settings › General › Advanced › Ask before a risky paste is on (the default) and bracketed paste is off, a single non-empty line with only trailing line breaks drops them and pastes unasked; any other paste holding a line break asks first, showing its first 8 lines, with Paste focused (Enter pastes as copied, Escape cancels, Tab reaches Cancel).
- Kitty's clipboard protocol, OSC 5522, as Ghostty 1.4 takes it: writes up to 64 MiB allowed; each read asks first, showing what it would read, with a choice to allow a program's password for the session; text, images and file lists, written and read alike on every system (on Windows, files with no text are also offered as `text/plain` when their paths can be typed for the session's shell); under mode 5522 a paste lists the clipboard's types with a password for one read.
- Kitty graphics, as Ghostty 1.4 takes them: images sent direct, from a file, a temporary file or shared memory, RGB, RGBA or PNG, zlib, in chunks, within a session's quota; placed at the cursor under the ground, between it and the text or over the text, cut and sized as asked, moving with scrolls, clears and resizes; Unicode placeholders and relative placements; animation, its frames composed and played on their clock, paused while its session is hidden. Payloads decode through SIMD. A hidden session gives its images' GPU textures back.
- Each session's environment names the terminal: `TERM=xterm-256color`, `COLORTERM=truecolor`, `TERM_PROGRAM=elyterminal` and `TERM_PROGRAM_VERSION`, in a WSL distribution too. It sets no `KITTY_WINDOW_ID`; a program asks for kitty graphics by the protocol's query.
- Drop: files dropped on the terminal type their paths at the cursor, as macOS Terminal does, each kept literal for the session's shell and followed by a space; a file or folder dragged from Files types its path the same way.
- Links: OSC 8 and plain URLs; the one under the pointer is underlined, unless its cells carry an underline of their own; Cmd-press (Ctrl-press off macOS) opens them. Inside herdr, while it takes the mouse, herdr opens them, web links only, as herdr does, whole where its pane wraps them, and underlines them while the key is held; with Shift the terminal opens what it sees.
- Focus reporting, title (OSC 0/2), scrollback limit per setting, find in scrollback (Ely's `FindWidget`).
- Idle history packed small, unpacked as it is read, on every system, as Ghostty 1.4 compresses its scrollback.
- Plain text passes the pty's scanners and the parser in runs, not a byte at a time.
- On Linux, through gpui's wgpu, text draws on whole device pixels at fractional scales and nothing tears, on Vulkan and on GL.
- A scrollbar over the history, along the terminal's right edge: a drag on its thumb scrolls, whatever the program does with the wheel. The thumb rests thin near the edge and widens while the pointer is over the bar or a drag holds it, as Windows Terminal's.
- Reset input modes, Cmd-R on macOS and Ctrl-Shift-R elsewhere, turns off mouse tracking and its formats, focus reporting off Windows, the kitty keyboard flags a program left, and shows a hidden cursor, the screen and the history kept, each mode it turned off logged. The same reset runs when a command the session's own shell ran ends, before the shell's own setup for its next prompt; a remote shell, a program's marks, macOS's bash 3.2 and cmd run none.
- Bell: no sound. The session row marks it until the session is shown.
- A cell's size in pixels, CSI 16 t, is answered, as 14 t and 18 t are, so image tools size images where the pty carries no pixel size, as on Windows.
- A prompt zsh draws again on a resize keeps its rows unreflowed, as kitty keeps them, so no copy of it goes into the history.
- A command's start clears the last command's failure, so the row and Ely are calm while ssh, cmd or a nested shell runs; a cmd session, and a bare `cmd` typed in PowerShell, mark their prompts and report their folder.
- Clear, Cmd-K on macOS and Ctrl-Shift-K elsewhere, drops the history and the screen's rows above the prompt the shell reads at, else above the cursor; on Windows, the rows above the cursor's row, clearing ConPTY's copy too.
- `elyterminal ctl`, while Settings › General › Advanced › Command line control is on, asks the running app through a local door only the user opens: `sessions` lists each pane by its pty's process id, `new [FOLDER]` opens a session, in FOLDER when given, shows it and prints its number, `read SESSION [LINES]` prints that pane's last rows, a line wrapped at the pane's edge as one line, `send SESSION TEXT` types text and Enter, `key SESSION KEY...` presses keys.


## 6. Main window and layout

- Ely's `ColumnShell`: sessions column, terminal column, right column. The window opens with blur when the setting is on.
- The sessions column and the right column toggle, each by a button at its end of the title bar or by key, and keep their state in settings, so the window opens as it was left.
- The sessions column and the right column resize by a drag on their border toward the terminal, on macOS, Windows and Linux, from 160 to 960 pixels; the widths are kept in settings once a drag rests, so the window opens with them.
- The window opens at the size it was left at, on macOS, Windows and Linux, and on macOS, Windows and X11 on the display and at the place it was left, else centered on the primary display: the size and place are kept in settings once they settle; a window left maximized opens maximized, with unmaximize returning to the size from before, while a full-screen window keeps the size from before; a kept size past the screen shrinks to it; the window is no smaller than 100 by 100, the least the settings keep. Initial size in cells, `window_columns` and `window_rows`, off by default, both set or neither, 20 to 500 and 5 to 200, sizes it at each start so the shown pane holds that many cells, over the kept size, the kept display and place still applying; a change sizes the window at once; a maximized window keeps the screen: left maximized, it opens maximized and unmaximizes to the kept pixel size, a change while maximized does not size it, and the cells apply again at the next unmaximized start.
- The title shows the active session's title, and no other text.
- The pointer over the terminal is the arrow; on Windows typing hides it until the mouse moves.
- Ely, the icon's girl, peeks over the window's top edge from behind it, on macOS, Windows and Linux; where no room lies above the window, at the screen's top or full screen, she stands inside it at its bottom left. She moves all the time, as she does in the films: she breathes, sways and blinks, and how the session shown is doing, waiting, an error, work, a finish or calm, moves her. Nothing but her shows: no frame, line or shadow around her. A hop lifts more of her from behind the edge, never her body off it. A press pets her, and wakes her from a doze. A drag moves her along the edge she stands on, and she stays where she is let go. Peek low, a switch in Settings, Terminal, off by default, keeps her down to her hair and ahoge until the pointer comes over her. She goes and comes with the window: hidden with it, minimized under GNOME's X11 too, clipped on X11 where any managed window above the terminal covers her so clicks there reach that window, and on Wayland, whose compositor may lay her over other windows, shown only while it is active; a window kept above it there may still lie under her, as under any popup. A switch in Settings, Terminal, turns her off.
- The title bar is transparent, as Ghostty's: the window's background, opacity and blur run under it, so it wears the terminal's color.
- Every control in the title bar takes its own press on every platform, the window buttons Ely draws on Windows and Linux too.
- Given a folder on the command line, `elyterminal [FOLDER]`, or after `--working-directory`, `-d` or `--startingDirectory`, the long ones also as one word with `=`, as a desktop's Open in Terminal passes `--working-directory=FOLDER`, and `-T TITLE` names the first session, as `x-terminal-emulator` passes a title, or dropped on the macOS app's icon, the first session starts there, and a folder dropped while the app runs opens a session there; a `wsl` session in a distribution's share starts that distribution there. cmd refuses a share as its folder, says so, and starts in the Windows folder.
- `elyterminal [-d FOLDER] [--noclose] -e PROGRAM [ARG...]` runs PROGRAM as the first session, without shell integration; its exit closes its pane, the last pane its session, and the last session the window, unless `--noclose` is given, which keeps that pane open with a notice line and ignores input until closed (without `-e`, `--noclose` holds nothing).
- Quit, closing the window and closing the last session or pane ask first while a pane runs a program past its shell or reports work, a shell at its prompt, macOS's login shell among them, asking nothing; Cmd-Q quits without a crash; Settings › General › Advanced › Ask before closing running sessions, on by default.
- Toggle Full Screen: Ctrl-Cmd-F on macOS, F11 elsewhere. Full screen draws no title bar; the columns' headers come back as it leaves.
- On Windows, Settings › General › Default terminal makes ELYTerminal open console programs started without a terminal, through the console delegation interfaces, for the current user; the session's window comes to the front, restored if minimized, and flashes where Windows keeps it behind; Restore gives the choice back.
- Off macOS the right column draws at 240 px or more, and a drag takes it no narrower, room for its toggle, the gear and the window's buttons; a window too narrow for both columns still squeezes it, and the toggle leads the gear, so the gear clips first.
- On macOS the sessions column draws at 190 pt or more, and a drag takes it no narrower, room for the traffic lights, its toggle, + and the profiles arrow; a window too narrow for both columns still squeezes it, as the right column's floor gives way; the Commands button stands at its foot.


## 7. Sessions panel

- A list of sessions. Each row: title, then the working directory, home as `~`.
- New session (+ and Cmd-T), close (row's ×, Cmd-W), select (press, Cmd-1…9, Ctrl-Tab and Ctrl-Shift-Tab).
- Panes: a session splits right or down, each pane its own terminal running the pane's program again in its folder, a handed Windows session's the default shell; Cmd-D and Cmd-Shift-D split, Cmd-] and Cmd-[ step, Cmd-W closes the focused pane and its last closes the session; off macOS Ctrl-Shift-E, Ctrl-Shift-O, Ctrl-Shift-N, Ctrl-Shift-P and Ctrl-Shift-W. Several panes stand apart, each in its border, the one holding the keys the stronger, with a gap between them and to the column's edges and no line of its own; the row's mark, the title, Files, Git and Duplicate session follow it. A drag on the gap between two panes resizes them, its line showing while hovered; Move pane left, right, up and down, Cmd-Option-arrows on macOS and Ctrl-Shift-Alt-arrows elsewhere, swap the focused pane with its neighbor that way.
- Profiles, as Windows Terminal's: the arrow beside + opens a menu of the user's profiles, each a name, a command line and a folder, kept in Settings › General › Advanced › Profiles, then the shells this system holds: on Windows pwsh, powershell, cmd, Git Bash and each WSL distribution, elsewhere each shell `/etc/shells` lists. A command line that names a program alone, or wsl with `-d` alone, runs with the shell's integration; any other arguments run as written, and the session reports no folder.
- A right press on a row opens a menu at the pointer: Rename session renames it; Duplicate session opens a session of the shell that row runs, in the folder it last reported, right after it and shown; Close session closes the row. A shell that reports no folder, as cmd does, duplicates into the folder it started in.
- A middle press on a row closes it as its × does, while Close session on middle press in Settings › General › Advanced is on; a middle press on the terminal stays the program's, and one on a row whose rename field is open passes by.
- A drag on a row moves it to another place in the list, and the session shown stays shown.
- Rename: a double press on a row's title, Rename session in its menu, or Rename session in the menu a right press on the terminal's title opens, opens a field in its place, the sessions column shown first; Enter keeps the name, Escape drops it. The name shows in the row, the terminal's header and the window's title over the program's own until renamed again; an empty name gives the title back to the program.
- A pane whose program ends closes; a session's last pane closing closes its row, and the last row closing closes the window.
- A bell in a hidden session marks its row.
- Settings › General › Advanced › Marks when the sessions column is hidden, off by default, shows a strip at the left while the sessions column is hidden: each session's status mark and bell, in the list's order, the shown one selected, its name on hover, and a click switches to it without opening the column.
- A row shows its session's status: working, with its progress where known; waiting on the user, for a permission, a question or a login; done; error; and a mark when the last command failed. Hover shows each record's program, title and message. A hidden session that starts waiting marks its row until it is shown.
- The mark is 3 by 3 dots that move: work ripples, or fills by its progress; waiting dips; a settled state draws its shape, then holds still.
- System notifications on macOS, Windows and Linux: a session that starts waiting, finishes or fails, a command that ran 5 seconds or more ending, and a program's OSC 9, 777 or 99 notification, post one while the window is not active or the session is hidden, one a session every 3 seconds at most; it names the session, and a press on it shows the window and the session. On macOS only the app bundle posts them.
- Groups: a row's menu puts it in a new group, whose name opens to type, in another group, or out of its group; a group's name renames on a double press and its menu ungroups it; the ungrouped rows come first, then each group in the order made, a drag moving a row inside its block; a new session joins the shown session's group, and a group no row holds goes.
- Restore: the next start opens the sessions left, their panes and split sizes, programs, folders, names and groups, not their scrollback, nor a pane `-e` started, nor a session Windows handed over, from `sessions.json` beside the settings, saved as they change; a pane whose folder is gone is left out; a start given a folder, a program or a title with `-T` opens only that, and keeps nothing. Settings › General › Restore sessions, on by default.
- The menu beside + ends with Choose folder for a new session…, which opens the system's folder chooser and starts the shown session's shell there.
- Commands: a keyboard button at the sessions column's foot, ahead of the pinned commands, opens a palette of every command with all its keys, in groups, searched by its words; Enter or a press runs the one picked where its keys would run it, the find box's own while it is open, Settings' own while Settings is open.
- Switch session: Cmd-P on macOS and Ctrl-Shift-S elsewhere opens a palette of open sessions searched by name; each row's right end shows the chords of its own command (Session 1…8 for the first eight, Last session for the last past the eighth) from Settings › Shortcuts that work while the palette is open, keeping its place number when its command has no such chord (unbound, bound only to keys the filter or list takes such as characters, Enter, arrows, Escape or editing keys, or ninth or later and not last) and × when closed; pressing such a shortcut while the palette is open closes it and shows that session, while bare digits still filter.
- Pinned commands: Settings › Shortcuts pins a command, all but the find box's and Settings' own; each pinned one stands as a button of its words at the sessions column's foot, in the table's order, and a press runs it in the shown session's focused pane. `pinned` in the settings lists them by name.


## 8. Right panel: Files

- A switch at the top, centered below the title bar: Git, Files.
- Files shows the active session's working directory as a tree, folders first, Git status colors on names.
- Double press: a folder opens, a file opens in the system's default app.
- A right press on a name opens a menu: Open opens it in the system's default app; New session here starts the shown shell in that folder, or a file's parent, right after the shown session and shown; Copy path puts the path on the clipboard. A right press on the Files tab reveals a row between the tabs and the tree, pushing the tree down, to choose one folder through the system dialog and start a session there. A second right press, choosing the action, switching to Git or hiding the panel closes the row. Blank space opens no menu; cancellation changes nothing and a failure is shown.
- Over ssh, a remote shell that reports its folder through OSC 7 naming its host shows that folder: Files lists it through an ssh of its own to the same destination, with the session ssh's options less its forwards and command, without a terminal or a password, so only a key, an agent or a shared connection reaches it; it marks no Git, and Open and New session here pass it by. Back at a local prompt Files shows the local folder again.
- It reloads when the session reports a new directory and at each prompt, and reads its open folders again each second while it shows, so a file another program makes, renames or deletes shows within a second, Git's marks with it.
- A row dragged from Files onto the terminal types its path there and gives the terminal the focus.

## 9. Right panel: Git

- Through the `git` command line. No libgit2.
- Shows the branch, staged and unstaged changes, a commit message field and Commit, and recent commits. Amend last commit reads on one line at any width the panel takes; where Commit does not fit beside it, Commit takes a row of its own, a long branch cut short in it.
- Stage and unstage a file. Press a file to see its diff in Ely's `DiffViewer`.
- Discard, which Ely's changes list draws on every unstaged and untracked row, asks first: an edit goes back to the index, a new file is deleted.
- Outside a repository it says so. A failed git command shows its error.
- It reloads at each prompt and on directory change.

## 10. Settings window

Cmd-, opens it; on Windows and Linux, which have no menu bar, so does a gear in the title bar. Categories on the left, rows on the right, each side scrolling on its own, Ely's components. Changes apply at once to every session and save. Closing it, or any window, on a Mac with a Touch Bar aborts nothing; the last terminal window's close still quits the app.

Three pages, General, Appearance and Shortcuts. Each shows its common rows; the rest fold under Advanced at its foot, shut as the window opens and at each page, and never saved.

- General
  - Language: English or 简体中文, for every window and the menu bar, applied at once; what programs, git and the system say stays as it comes.
  - Shell: a path; empty runs the login shell, on Windows `pwsh`, else `powershell`, else `cmd`. On Windows a session takes the registry's environment as it starts. On Windows Shell and a profile's program refuse a program that opens a window of its own, `git-bash.exe` among them, and name Git's `bin\bash.exe` when it lies beside it. An App Execution Alias, as a Store install of PowerShell 7 leaves it, starts unread by that check, and counts for the empty Shell only where no folder on `PATH` holds a program of that name. A Shell that names no program at start or at New session runs the default shell and says so in a dialog; the setting is kept until changed. A Shell that opens a window of its own is still refused at start, naming `shell`, and at New session in a dialog without starting a session.
  - Start in: Home, which a `wsl` session takes as its distribution's own, the active session's folder, or a folder of your own, whose row shows while Start in says Folder or a folder is saved; Folder with none saved waits for one, and the folder saved sets it; a saved folder that is gone starts sessions in Home and says so in a dialog.
  - Restore sessions: a switch, on by default.
  - Ely: a switch.
  - Check for updates automatically: a switch, on by default, which checks at start and once a day.
  - Updates: the running version and what the last check found (showing the running version during a check and after a failure too), with Check now; a newer release brings Update, which downloads this copy's file of it, checks its SHA-256 against GitHub's, and installs it in place: on macOS the app from the disk image, its signature and team checked; on Windows the zip's files, files in use moved aside until the next start; on Linux the AppImage, the tarball's binary, or the DEB or RPM through `apt-get` or `dnf` as root through `pkexec`; then Restart, which asks first while a program runs. One an automatic check finds posts a notification.
  - Explorer menu (Windows only): adds or removes Open in ELYTerminal on a folder's and a folder background's right-click menu, and this copy's folder on the user's PATH, so `elyterminal .` in Explorer's address bar opens a session there, for the current user, and says which copy it opens; the installer's uninstaller takes its folder off PATH.
  - Default terminal (Windows only): as section 6 says.
  - Advanced
    - Scrollback lines.
    - Option as Alt: off, left, right, both (macOS only).
    - Natural text editing: a switch, on by default (macOS only); Option and Command edit by word and line, as the shell expects.
    - Copy on select.
    - Right click pastes: a right press copies and clears the selection, or pastes when none, as Windows Terminal does; on by default on Windows.
    - Ask before a risky paste, and Ask before closing running sessions: as sections 5 and 6 say.
    - Close session on middle press: a switch, on by default; off, a middle press on a session's row does nothing.
    - Marks when the sessions column is hidden: a switch, off by default; on, a strip at the left shows each session's status mark while the sessions column is hidden.
    - Peek low: a switch, off by default.
    - Command line control: a switch, off by default, that opens the door `elyterminal ctl` asks through.
    - Profiles and snippets: as section 7 says.
- Appearance
  - Theme: a grid of previews; on Omarchy, the Omarchy theme first; the user's themes after the built-in ones, then New theme, which makes one from Ely Dark and wears it. While a theme of the user's is worn, its name, its 21 colors (background, foreground, cursor, cursor text, selection and the 16 ANSI colors), each picked as a swatch and set in a color picker, and Delete, after which Ely Dark takes its place.
  - Separate dark theme: a switch; when on, a second grid for dark mode.
  - Font family: a list of installed fonts. Font size.
  - Cursor style: block, bar, underline, hollow, with a live preview beside it.
  - Background opacity: a slider, 0 to 100%. Background image: a picture under the terminal or the window, at that opacity, chosen as a file.
  - Advanced
    - Interface font and Interface size: a family picker with a sample line, the system's font by default, and 12 to 16 px, 13 by default, for the chrome of every window; the terminal keeps its own font.
    - Fallbacks: installed families tried in order for a character the family lacks, each added, changed or removed in a list of pickers. CJK font: a family Chinese, Japanese and Korean characters draw in, with their marks and variation selectors, before Family, empty by default, cleared by Clear. Weight, 100 to 900, 400 by default, normal text's; bold sits 300 above it, up to 900. Line height. Ligatures. Antialiasing, on Windows and Linux: Grayscale, as Windows Terminal draws, by default, or Subpixel, which gpui draws only on an opaque window.
    - Cursor blink, and glide, on by default, which slides the cursor to its new cell in 90 ms.
    - Picture scope: the terminal's column, or the whole window, the title bar too. Picture size: cover, contain, fill, auto, or a width and a height such as `51% auto`. Picture position: a place such as `right top` or `125% 100%`. Picture repeat: no repeat, across, down or both. Gradient: a switch, an angle in degrees and two colors, painting over the picture. Picture opacity: a slider, 0 to 1. Mask: a switch, an angle in degrees and two to sixteen stops whose alpha fades the picture, and the mask's size and position as CSS's `mask-size` and `mask-position`. Background blur: a switch. Backdrop, on Windows 11 from build 22621: Acrylic, Mica or Mica Alt.
    - Initial size in cells: a switch, off by default, then columns and rows, which open the main window sized for them.
    - Padding: horizontal and vertical; a program's background reaches the terminal's bottom and right edges past the last whole cell, the bottom only from a row whose every cell has a ground of its own, no prompt and no powerline glyph, as Ghostty extends it; Extend background to edges, on by default, allows it, and switched off keeps every ground in its cells, as Ghostty's `window-padding-color = background`.
- Shortcuts: every command with its keys, a search, Change, which takes the next key pressed for that command, and its own keys back; `shortcuts` in the settings holds the chosen keys.

## 11. Background blur

- macOS: gpui's `WindowBackgroundAppearance::Blurred` (NSVisualEffectView).
- Windows: gpui's `Blurred` (acrylic accent), or on Windows 11 from build 22621 its `MicaBackdrop` or `MicaAltBackdrop` as Backdrop says; earlier builds keep Acrylic. On Windows 10, whose DWM drags an acrylic window seconds behind the pointer, the glass clears while the window moves or sizes and blurs again when it rests; Windows 11 keeps its acrylic throughout. On Windows 11, ELYTerminal asks DWM for rounded corners (`DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND`), so Acrylic and clear windows keep rounded corners and the thin border; maximized and full-screen windows stay square, as Windows draws them.
- Wayland: gpui's `Blurred` takes `ext_background_effect_v1` on the window's surface, which GNOME 51, Plasma 6.7 and Hyprland support, else `org_kde_kwin_blur`; ELYTerminal reads the compositor's globals and logs which gpui takes. Hyprland honors it only while its own blur is on, which Omarchy 4.0.4 turns off.
- X11: ELYTerminal sets `_KDE_NET_WM_BLUR_BEHIND_REGION` (CARDINAL, 32) on the window, as Ghostty does; removes it when blur turns off.
- A compositor with neither protocol shows transparency without blur. The app logs which path it took.

## 12. Menus and shortcuts

- macOS menu bar: ELYTerminal (Settings, Quit), Shell (New Session, Close Session), Edit (Copy, Paste, Select All, Find, Clear), View (Toggle Sessions, Toggle Right Panel, Bigger, Smaller, Reset Size, Toggle Full Screen), Window.
- The same shortcuts on Windows and Linux with Ctrl-Shift for terminal-colliding keys. On Windows Ctrl-V pastes too, Ctrl-Insert copies and Shift-Insert pastes, as in Windows Terminal.
- Every shortcut may be changed, in Settings › Shortcuts or in `shortcuts` in the settings; the menu bar shows the keys in force. A key the settings give one command takes it from another's own, so a settings file from before a new own key still starts. Tab, Shift-Tab, F6 and Shift-F6 stay Ely's and the program's.
- Edit › Clear clears the terminal.
- Reset input modes has a key and a row in Shortcuts, as any command.


## 13. Acceptance

- Each chapter's tasks ticked in `TASKS.md` with a passing review in `tasks/reviews.md`.
- `cargo verify` passes: fmt, clippy with `-D warnings`, tests, no file over 1000 lines.
- CI green on macOS, Ubuntu and Windows.

## 14. Icon and the macOS app

- The icon is Ely, a girl with long pink hair, holding a terminal in front of her.
- macOS: the icon on the rounded square macOS gives app icons. Windows and Linux: the figure alone, no ground, flat, as Papirus draws.
- `scripts/mac-app.sh` builds `ELYTerminal.app` from a release build with its icon, signed ad hoc, or for a release with Developer ID and notarized, and a disk image holding it beside a link to Applications.

## 15. Release

- A release on GitHub, tagged `vVERSION`, carries three builds: the macOS disk image (Apple silicon, signed with Developer ID and notarized), a Windows zip (x86_64, and ARM64, which CI builds and keeps at each push) and a Linux tarball (x86_64). The Linux tarball's binary also comes as a DEB, an RPM and an AppImage, which a maintainer adds to the release. The DEB registers `/usr/bin/elyterminal` as an `x-terminal-emulator` alternative and removes it with the package.
- The Windows executable carries the icon. The Linux tarball carries the icon and a desktop entry, and the window names itself after it, `com.zacharyzhang.elyterminal`, as the macOS bundle does.
- Each build comes from its platform's script: `scripts/mac-app.sh`, `scripts/windows-zip.ps1`, `scripts/linux-packages.sh`, which builds once on Ubuntu 22.04, glibc 2.35, and packs the tarball and the three packages. The macOS one runs on the signing runner, through the Release workflow.
- Homebrew installs the disk image from the org's tap, `ely-open-source/tap/elyterminal`, and winget the zip as `ELYOpenSource.ELYTerminal` once Microsoft's catalog takes the manifest, both filled from each release's digests by `scripts/package-managers.sh`. The install guide tells SmartScreen's warning from a Defender detection and says how to report a false positive.
- Windows also gets an NSIS installer, `ELYTerminal-VERSION-windows-ARCH-setup.exe`, from `scripts/windows-installer.ps1`: for one user, with a Start menu entry and an uninstaller that leaves the settings.


## Deferred

Tabs inside a session, sixel, push and pull, quick terminal.
