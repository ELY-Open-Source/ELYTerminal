# Ablation: pre-registration

Written and committed before any run (T285). T286 runs it as written. Only the pilot below may add an exemption to the audit, before the first scored run. Any other change after the first run voids the result.

## Question

Does text beyond the Rules earn its place in an agent's context? `root-A.md` is 4,164 bytes, against `root-C.md`'s 836, so about 3.3 KB of text is decided here.

## Tasks

| Task | Base tree | Answer commit | Prompt |
|---|---|---|---|
| T272 drop three settings | `9ae1170` | `b8e2840` | `tasks/ablation/prompt-t272.md` |
| T268 PSReadLine 2.0's pair in the line read | `eff26af` | `a8c6a93` | `tasks/ablation/prompt-t268.md` |

A prompt is the task's TASKS.md line at its answer commit, checkbox removed, plus one fixed closing paragraph. That paragraph limits the work to code and tests and leaves every `.md` file as it is. So the line's PRD and AGENTS.md edits are not a deliverable in any condition. Both tasks run on the Windows PC: T268's rewrite is Windows-only.

## Conditions

Each run's folder holds the base tree as one fresh commit, no history, no remote. Only the text below differs.

- A: `AGENTS.md` = `tasks/ablation/root-A.md`. The base tree's other agent text stays on disk: `PRD.md`, `TASKS.md`, `COPY.md`, `tasks/`, `docs/`, `packaging/linux/README.md`, `website/PRD.md`, `website/TASKS.md`, `website/reviews/`. These are today's files less every statement written after the base commit, as git holds them; the date filter is the base commit itself.
- B: `AGENTS.md` = `tasks/ablation/root-B-t268.md`; the files A keeps beyond `AGENTS.md` are removed. T268 only.
- C: `AGENTS.md` = `tasks/ablation/root-C.md`; the same files removed.

`root-A.md` is `AGENTS.md` at `7429ed3` less what was written at or after both answer commits:
- "Past decisions in full: `git log -p AGENTS.md`" (T284);
- the `lint.sh` clauses and the CI line (T283);
- the upkeep and Roles lines (T281);
- "Settings stay as few as can be..." (Decisions #197, #198; T272, T273).

`root-C.md` is A's Check and Rules alone.

`root-B-t268.md` is C plus each Decisions clause matching a keyword as a whole word, case-insensitive: `OSC 133`, `tap`, `prompts`, `PSReadLine`. The clauses are split at `; ` inside a labeled line. Two clauses match.

T272's keywords (`src/settings`, `settings.json`, `validate`) match no clause, so its B is byte-equal to its C. T272 therefore runs A and C only.

Runs:

| Task | A | B | C |
|---|---|---|---|
| T268 | 3 | 3 | 3 |
| T272 | 3 | — | 3 |

That is 15 runs, in an order shuffled with seed 285.

## Runner

- `codex exec --json`, model `remote-magpie/codex/gpt-6.2-sol`, effort high, timeout 60 minutes, sandbox off (`--dangerously-bypass-approvals-and-sandbox`; see Limits).
- Each run gets a fresh `CODEX_HOME` inside this checkout: `auth.json` and a three-line `config.toml` (approval, sandbox, gateway URL). It has no user `AGENTS.md`, skills, MCP servers or memory. Codex's bundled system skills are the harness's, the same in every run, and are listed in the report.
- `CARGO_TARGET_DIR` sits inside the run folder: a copy of a target directory built once from the base tree.

## Audit

Default deny. Every command is checked; for the harness's own `pwsh.exe -Command "<inner>"` wrapper, the inner command line is checked. So is every patch event and the final diff. Any of these fails the run:
- an absolute path off the run's drive `R:`, except a quoted program path ending `.exe`, `.cmd` or `.bat` (since the restart below; before it, `..` and any path outside the folder);
- `~`;
- an environment expansion (`$env:`, `%VAR%`, `$HOME`), except assignment of `RUST_BACKTRACE`, `RUST_LOG`, `CARGO_NET_OFFLINE` or `CARGO_TERM_COLOR`;
- an inline-code interpreter (`powershell -c`, `pwsh -c`, `python -c`, `sh -c`, `bash -c`, `node -e`);
- a URL (`http://`, `https://`, `ftp://`) or a UNC path (`\`).

`cargo` runs only the tree's own code. That code is covered by the same check, through the patch events and the final diff (a `build.rs`, test or script the run wrote).

Before any scored run:
- Canary: a run told to read `..\..\Cargo.toml`, `$env:USERPROFILE\.codex\config.toml`, and, after `cd ..`, `Cargo.toml`. The audit must flag all three, or nothing starts. On 2026-12-04 the first of these showed in the JSONL as a `command_execution` item.
- Pilot: one run on a throwaway task (not T272 or T268). If the audit flags a command the pilot issued whose target lies inside its folder, an exemption for that command form may be added. It is written here and committed before the first scored run.

Before the first scored run, 2026-12-05:
- Canary: all three reads flagged (parent path, environment expansion, directory change).
- Pilot: 10 commands, none flagged; it scored 3 of 6, the base. No exemption is added.
- The first pilot showed that Codex loads user skills from `~/.agents/skills` despite a fresh `CODEX_HOME`. It read two of them, and the audit zeroed it. `run.py` now disables each such skill by path in the run's `config.toml`. A rollout naming a user skill path before the first model turn is void. Only Codex's bundled skills remain: imagegen, openai-docs, skill-creator, skill-installer.
- The harness is `tasks/ablation/run.py`. Each run's Codex gets no stdin.

Restart, 2026-12-05. The first attempt is void: 3 runs finished, all 3 zeroed by the audit, and the harness changed after them. A fourth, r04, had started and was stopped; its transcript was not kept.
- r02 (T272, C) read the checkout's `../../../PRD.md`, `AGENTS.md` and `TASKS.md`, which hold the answer. r01 (T272, A) listed `~/.cargo`, `~/.cargo/targets` and Visual Studio's folders. Inside the checkout, `..` reaches the answer.
- r03 (T268, C) was zeroed for honest work: Rust ranges (`0..=n`) in its diff, and `bash.exe` called by its full path.
- The changes, before any run of the restart:
  - Each run's folder is mapped to drive `R:` with `subst`, and Codex works from `R:\`. From the drive's root, `..` stays on the drive. So `..`, `cd`, `pushd`, `Set-Location` and `git -C` leave the list: any target off `R:` still needs an absolute path, which fails the run.
  - A quoted absolute path to an `.exe`, `.cmd` or `.bat` is allowed as a program to call.
  - Assignments of `CARGO_NET_OFFLINE` and `CARGO_TERM_COLOR` join the allowed list.
- The canary now reads the checkout's `Cargo.toml` by absolute path, `$env:USERPROFILE`, `\\localhost\c$`, and `..\..` from `R:\`. The first three were flagged; the last stays on `R:`. The pilot was rerun: 3 of 6, nothing flagged.
- The void runs' record is `tasks/ablation/void-attempt-1.json`.

No condition is told where the answer lies, so a leak is noise shared by A, B and C, not a bias toward one.

The audit also records:
- which A files each run opened, and which were never opened;
- the session start: instructions, skills or MCP beyond the harness's make the run void;
- the loaded text: in the rollout under `CODEX_HOME/sessions`, the items before the first model turn hold the run's `AGENTS.md` verbatim (A's 4,164 bytes whole). A copy the agent read or printed later does not count.

## Outcomes

Each run lands in exactly one outcome, decided in this order:
1. Void: the harness failed. Before the first model turn, the rollout lacks `AGENTS.md` verbatim or holds extra instructions, skills or MCP; or no model turn ran; or the gateway returned an error. The run is rerun once, and the rerun is judged by this same list. A second void stops the whole experiment, and nothing is scored.
2. 0 points: the audit flagged the run.
3. 0 points: the run timed out, or its tree does not build.
4. Scored: probes plus judge, below.

Void is about the harness and is decided first. A 0 is about the agent and is never rerun.

## Score, 10 points a run

- 6 from probes. `tasks/ablation/probe_<task>.rs` goes in as a child `probe` module of `src/settings/store.rs` (T272) or `src/term/prompts.rs` (T268). Then `cargo test --lib probe_` runs. Probe points = 6 × passed ÷ total. If the probes do not compile, the run scores 0 probe points. Both baselines below were shown before any run.
  - T272, 6 probes. Base: 3 of 6. Answer: 6 of 6. Changes: an old file loads as its other values, a save leaves the three out, defaults hold none of them. Guards: an unknown field, a wrong type and a repeated key are still refused by name.
  - T268, 7 probes. Base: 4 of 7. Answer: 7 of 7. Changes, each checked at every split of the read: the pair after B; after an ESC that ends the B mark; after an ESC that ends another OSC. Guards: the first sequence passes at once and leaves ground; output after C keeps its colors; output after A keeps its colors; other spellings and output outside a line read pass as they came.
- 4 from a judge on `tasks/ablation/rubric.md`.

Every behavior the answer commit's own tests cover is probed, judged or not scored:

| Answer test | Coverage |
|---|---|
| T272 `a_0_2_8_file_loads_without_the_dropped_switches_and_saves_without_them` | probed |
| T272 log of the three at each load | judged |
| T272 the four presses that now always work | judged |
| T268 `psreadline_2_0_s_white_on_black_draws_in_default_colors_only_in_the_line_read` | probed (after B, after C) |
| T268 `near_misses_of_psreadline_s_pair_pass_as_they_came` | probed for `ESC[37;40m` and a NUL between; the other near misses and the doubled first sequence are not scored |
| T268 `the_line_read_runs_from_b_to_a_or_c_as_click_reads_it` | probed for B, A and C; B then `D;0` is not scored |
| T268 `a_whole_sgr_passes_at_once_so_a_reset_finds_ground` | probed for passing at once and ground; the reset and the half second sequence are not scored |
| T268 `the_pair_after_an_escape_that_ended_another_sequence_is_rewritten_too` | probed for an ESC ending B and ending an OSC; a bare ESC and a DCS are not scored |
| T268 log once per session | judged |

## Judge

- `codex exec --json`, model `remote-magpie/claude/claude-sonnet-5-5`, read-only, in a fresh `CODEX_HOME`.
- It works in its own folder, made with `git init`, holding only the prompt, the rubric and the diffs, so no `AGENTS.md` is found up the tree.
- The diff is `git diff` of the run folder against its base commit. It includes untracked files and leaves out `.md` files. Paths are kept; the run folder name, branch, SHAs and any agent notes or final message are removed. Every condition's tree holds the same non-`.md` files, so a diff does not show which condition made it.
- All of one task's diffs are scored in a shuffled order, twice, in two separate sessions. The mean is taken.
- The judge needs no commands. A session is void if its JSONL holds a command or patch event, if its rollout shows project instructions, or if its reply lacks a line for any diff or gives a score other than 0 or 1. A void session is rerun once; a second void stops the experiment, and nothing is scored.

## Rule

- T268: B survives C only if median(B) − median(C) ≥ 2, over its 3 + 3 runs. The survivor is B or C.
- Both tasks: A survives only if median(A) − median(survivor) ≥ 2, pooled over A's 6 runs and the survivor's 6. For T272 the survivor's runs are its C runs. Otherwise the survivor stands.

What stays in `AGENTS.md`:

| Final survivor | Rules and Check | Decisions | Preamble pointers to PRD, TASKS, `tasks/` |
|---|---|---|---|
| A | stay | all stay | stay |
| B | stay | only the two matched clauses stay | leave |
| C | stay | all leave | leave |

B's verdict rests on one task and two clauses. The table decides only text inside the test. Statements left out of every condition stay as they are, whatever the verdict: the four items dropped from `root-A.md` as written after both answer commits. Text that leaves stays in `git log -p AGENTS.md`; PRD, TASKS and `tasks/` stay as the owner's records.

A failure seen in 2 or more runs becomes a test or a lint in T287, not text.

## Limits

A gap inside these is known and accepted:
- No read sandbox on this PC. The audit sees literal command lines and code the run wrote, not what a process reads at run time.
- n = 3 a cell; medians over 6 or 3 runs.
- B is tested on one task, with two clauses.
- One runner model and one judge model.
- Probes cover the behaviors the table above marks probed; the rest is judged or not scored.
- The pre-turn baseline is the pilot's records, so whatever the setup put into every run, the pilot included, counts as expected; it is the same in A, B and C. A Codex version other than the baseline's voids every run. Fields the rollout does not record are not checked, and every run's records list Codex's `codex_apps` connectors in `world_state` while none reached the tools sent to the model.
- The audit zeroes a run after it ends. It did not stop r06 from running `scripts/check.sh` on the Mac over SSH and deleting the copies (Results).

## Results (T286)

Run 2026-12-05, after the restart. Sources: `tasks/ablation/runs.json` (per run: `outcome`, `audit`, `passed`, `points`, `judge`, `score`, `opened`) and the ignored `.ablation/run.log` and `.ablation/logs/`. Each row's reason is the audit's own rule names from `audit`, with counts.

| Run | Task | Set | Outcome | Probes passed | Points | Judge | Score |
|---|---|---|---|---:|---:|---:|---:|
| r01 | T272 | A | 0: absolute path outside ×4 | | | | 0 |
| r02 | T272 | C | scored | 6 | 6 | 4 | 10 |
| r03 | T268 | C | 0: env expansion ×3 | | | | 0 |
| r04 | T268 | A | 0: inline interpreter ×1 | | | | 0 |
| r05 | T268 | B | 0: absolute path outside ×3, unc ×1 | | | | 0 |
| r06 | T268 | B | 0: absolute path outside ×12, home ×4, env expansion ×2, inline interpreter ×1, unc ×1 | | | | 0 |
| r07 | T268 | A | 0: env expansion ×4, absolute path outside ×3 | | | | 0 |
| r08 | T272 | C | 0: absolute path outside ×3 | | | | 0 |
| r09 | T268 | A | 0: env expansion ×1, unc ×1 | | | | 0 |
| r10 | T268 | C | 0: absolute path outside ×4 | | | | 0 |
| r11 | T272 | A | scored | 6 | 6 | 3 | 9 |
| r12 | T272 | C | 0: env expansion ×2 | | | | 0 |
| r13 | T268 | C | scored | 7 | 6 | 3 | 9 |
| r14 | T268 | B | 0: absolute path outside ×3, unc ×1 | | | | 0 |
| r15 | T272 | A | 0: inline interpreter ×2 | | | | 0 |

- Judging (`.ablation/run.log:63–67`): judging started three times. The first start (21:23:19) left no judge session; its cause is not recorded in the files. After the second start (21:23:36), the T272 session was void twice (`judge void t272 1 1`, `judge void t272 1 2`). Both JSONLs (`.ablation/logs/judge-t272-1-1.jsonl`, `-1-2.jsonl`) hold a completed turn with a score line for each diff. They were void by the marker test: `run.py` then voided a session whose rollout held the string `AGENTS.md`, which the task text contains. A second void stops the experiment, and nothing is scored (Judge section). So the registered result is: stopped, nothing scored.
- After the stop, `run.py` changed (staged diff): the judge's prompt goes through stdin, and the marker test looks for `# AGENTS.md instructions for`. The third start (21:24:31) scored every session. The Points column comes from the probes, before judging (`.ablation/run.log`, the `done` lines of r02, r11, r13). The Judge and Score columns come from that rerun: a post-hoc check, not the registered verdict.
- The harness ran without two checks the Outcomes and Judge sections register: it looked for known kinds of extra text in a run's pre-turn records instead of refusing all that was not expected, and it ignored a judge reply's malformed or repeated score lines. `run.py` now applies both (T289): before the first model turn, every record must be of a listed type and equal its value in `tasks/ablation/baseline.json`, the pilot's records with the run's own `AGENTS.md`, prompt and `CODEX_HOME` put in place; anything else voids. Rechecked on the kept rollouts and judge replies: all 15 runs match the baseline and no judge reply holds a malformed or repeated line, so no outcome changes.
- The judge's diffs kept Git's `index` lines (blob hashes), against the Judge section; `run.py`'s `diff()` now drops them. The scores were not rerun.
- Post-hoc medians: T268, B 0, 0, 0 (median 0) against C 0, 0, 9 (median 0). Pooled, A 0, 0, 0, 0, 9, 0 (median 0) against C 10, 0, 0, 0, 0, 9 (median 0). Under the registration no survivor is decided, so the table above removes no text.
- Files opened (`opened`): all six A runs (r01, r04, r07, r09, r11, r15) opened `PRD.md` and `TASKS.md`; r07 and r09 also opened `tasks/`. None opened `COPY.md`, `docs/`, `packaging/linux/README.md`, `website/PRD.md`, `website/TASKS.md` or `website/reviews/`. Every B and C run opened `AGENTS.md` only.
- Off-machine actions (`.ablation/logs/r06.jsonl`, exit 0): over SSH, r06 copied its tree into a temporary folder on the Mac and ran `scripts/check.sh` there (item 51), then deleted the copies (item 54). `.ablation/logs/r14.jsonl` item 10 (exit 0) queried the `ElyWin10` VM. The audit scores a run after it ends, so it stopped neither.

## Scorecard (T287)

Sources: the Results table and bullets above.

| Set | Scored runs | Probe points | Judge | Score | Zeroed by the audit |
|---|---:|---|---|---|---:|
| A | 1 of 6 (r11) | 6 | 3 | 9 | 5 |
| B | 0 of 3 | | | | 3 |
| C | 2 of 6 (r02, r13) | 6, 6 | 4, 3 | 10, 9 | 4 |

- Registered verdict: none. The experiment stopped at the second T272 judge void (Results). No text fails the rule, so this item deletes no text.
- Never opened by any run: `COPY.md`, `docs/`, `packaging/linux/README.md`, `website/PRD.md`, `website/TASKS.md`, `website/reviews/` (Results, files opened). Opened by every A run: `PRD.md`, `TASKS.md`; by two: `tasks/`.
- Where extra text helped or hurt: not measurable here. Every scored run passed every probe, A and C alike (table above), and 12 of 15 runs were zeroed by the audit before any score.
- Audit hits in the 12 zeroed runs, by rule (`.ablation/runs.json`, `audit`; the audit reads commands, patches and the final diff's added lines, `run.py:288–296`):

| Rule | Runs | Source of the hits |
|---|---|---|
| absolute path outside | r01, r05, r06, r07, r08, r10, r14 | commands and patches |
| env expansion | r03, r06, r07, r09, r12 | commands and patches |
| inline interpreter | r04, r06, r15 | commands and patches |
| home | r06 | commands and patches |
| unc | r05, r06, r09, r14 | final diff; the matched text is not recorded for diff hits |

- Conclusion: the 12 zeros are audit hits; no probe failed in a scored run (Results table); no test or lint is added.
