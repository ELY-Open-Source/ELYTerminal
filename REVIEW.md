# REVIEW.md

Don't repeat the mechanical checks verify already catches; review only what a machine can't. The reviewer is read-only: it changes no files and makes no commits. This file as it stands in the working tree is the standard, not the version in the commit under review.

## Input

Review the commit range, not the working tree; the first line of the report names the tip hash reviewed. Four inputs are required: the task item, the done criterion, the commit range and the verify result. If any is missing, report only what is missing and give no verdict. The working tree is the main branch, not the commit under review: read files with `git show <hash>:<path>`.

## Focus

1. Is each done criterion met, with evidence from a real run rather than a claim?
2. Overreach: changes that map to no task item.
3. Swallowed errors, fallbacks, failures disguised as normal results.
4. Overdesign: new abstractions with no second real user, reserved extension points, old and new implementations side by side.
5. Behavior changed with no test that fails because of it; a bug fixed without a test that failed first.
6. Changes to the checks themselves (verify, tests, CI, lint config, AGENTS.md): were they loosened? Was a rule that could be a check written as text instead?
7. Compatibility: if a persisted structure or an external contract changed, do old data and old callers still work?
8. Partial failure and concurrency: does a failure midway leave a half-finished state? Does running it again give the same result?
9. Keys, tokens or personal data in code or logs.

## Verdict

- Must fix: any item above holds, or the change causes wrong results, data corruption or a crash. One is enough for FAIL. Tag each one "blocking" or "deferrable": blocking if, left unfixed, the done criterion can't be met, or it causes errors, data loss or a security problem; everything else is deferrable.
- The checks' own implementation (lint, the verify script) counts as must-fix in only two cases: it misses the main cases of a rule, or it flags compliant code as non-compliant. Missing an edge-case input is deferrable.
- Pre-existing: there before the change and not made worse. Log it in one line; don't send it back.
- Style, naming, optional optimizations: don't report.

Don't send work back for suggested enhancements, personal preference or features the PRD doesn't ask for.

One line per issue: `path:line — issue — basis`. The last line is only PASS or FAIL. A re-review checks only the last round's issues and the new commits; an issue missed last round is reported late only if it is blocking.

## Two other reviews

- Plan review, given TASKS.md and the goal: can each done criterion be verified by a command? Does the plan cover the goal without doing more? Are dependencies missing, wrong or circular? Do items that run in parallel change the same files? Is each item small enough to review in one pass?
- Overall review, given the full commit range and the acceptance criteria: check only what lies between items. Are interfaces and naming consistent? Is anything implemented twice? Does a later item break an earlier one's behavior? Is any requirement covered by no item?

## Project-specific

Pitfalls this project has hit, 12 at most, each written as "changed what → check what", with its source. At 12, delete one before adding one.
