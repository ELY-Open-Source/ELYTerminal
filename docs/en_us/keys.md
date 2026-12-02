# Keys

English / [中文](../zh_cn/keys.md)

Settings › Terminal › Shortcuts lists them all, as this platform binds them, and changes any: Change takes the next key you press for that command, Escape keeps its keys, Backspace leaves it without one, and the arrow beside a changed one brings its own keys back. `shortcuts` in `settings.json` holds the same, a list of keys by command, such as `"shortcuts": {"clear": ["ctrl-alt-l"]}`. A key you give one command takes it from another command's own keys. Tab, Shift-Tab, F6 and Shift-F6 cannot be taken: they move the focus, and in the terminal they go to the program. The Commands button at the sessions column's bottom, ahead of pinned buttons, opens a palette of every command with its keys (Find's only while the find box is open, Settings' while Settings is open, and Open commands is left out); type to search, then press Enter or click to run. Pinning a command in Shortcuts (except Find's and Close Settings) adds its button in order at the sessions column's bottom to run in the focused pane, and unpinning removes it; `settings.json` holds `pinned`, such as `"pinned": ["split_right", "clear"]`.

| | macOS | Windows and Linux |
|---|---|---|
| New session | Cmd-T | Ctrl-Shift-T |
| Close the pane, or the session with its last | Cmd-W | Ctrl-Shift-W |
| Split right, split down | Cmd-D, Cmd-Shift-D | Ctrl-Shift-E, Ctrl-Shift-O |
| Next, previous pane | Cmd-], Cmd-[ | Ctrl-Shift-N, Ctrl-Shift-P |
| Move the pane left, right, up, down | Cmd-Option-arrows | Ctrl-Shift-Alt-arrows |
| Session 1 to 8, last | Cmd-1 to Cmd-8, Cmd-9 | Alt-1 to Alt-8, Alt-9 |
| Next, previous session | Ctrl-Tab, Ctrl-Shift-Tab | Ctrl-Tab, Ctrl-Shift-Tab |
| Sessions column | Cmd-B | Ctrl-Shift-B |
| Right column | Cmd-Alt-B | Ctrl-Shift-Alt-B |
| Copy, paste | Cmd-C, Cmd-V | Ctrl-Shift-C, Ctrl-Shift-V; on Windows Ctrl-V pastes too, and Ctrl-Insert copies and Shift-Insert pastes |
| Copy the selection, or paste when none | Right press, with Settings › Terminal › Right click pastes on | Right press, with that switch on; on by default on Windows |
| Select all | Cmd-A | Ctrl-Shift-A |
| Find | Cmd-F | Ctrl-Shift-F |
| Clear the history and the screen above the prompt | Cmd-K | Ctrl-Shift-K; on Windows the history alone |
| Reset input modes | Cmd-R | Ctrl-Shift-R; no longer reaches the shell as Ctrl-R |
| Bigger, smaller, reset size | Cmd-=, Cmd-minus, Cmd-0; Ctrl with the wheel | Ctrl-=, Ctrl-minus, Ctrl-0; Ctrl with the wheel |
| Open a link, underlined while the pointer is over it | Cmd-press | Ctrl-press |
| Full screen | Ctrl-Cmd-F | F11 |
| Commands palette | Cmd-Shift-P | Ctrl-Shift-Space |
| Settings | Cmd-, | Ctrl-, |
| Minimize | Cmd-M | |
| Quit | Cmd-Q | Ctrl-Shift-Q |
