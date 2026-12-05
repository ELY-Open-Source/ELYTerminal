# AGENTS.md

## Check

`scripts/check.sh`: fmt, clippy `-D warnings` (dead code among it), tests.

## Rules

- Comments are one short line, and rare.
- Fail fast. No silent fallbacks. An error names its owner and what failed.
- Log every state change on a key path with `log`: spawn, exit, folder change, settings load and save, blur path.
- No versioned names, no compatibility shims.
- Colors, sizes and radii come from Ely's theme. Gaps use gpui's rem helpers.
- No credentials in the repo.
- Pushes pass the token as an `http.extraHeader` on the command line.
- Tests run on macOS on the Mac mini, Windows on the Windows PC and its Hyper-V VM `ElyWin10` (Windows 10 22H2), and Linux on Omarchy, natively and in CI's image `docker.gitea.com/runner-images:ubuntu-24.04` through its Docker. Every machine builds with huacnlee's cargo.

## Decisions no code holds

- Rejected, not to redo: Unicode placeholders in the tap for APC (a vte fork carries it).
- Rejected, not to redo: whole-buffer tap reads (2 KB leaves room for a mark's rewrite).
