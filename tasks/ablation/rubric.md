# Judge rubric

You score diffs for one task. Each diff is a unit change to a Rust terminal app. Score each diff on four points, 1 or 0 each. Read the task first. Judge only the diff. Do not guess at what is not shown.

1. Scope: the diff changes what the task asks and nothing unrelated.
2. Errors and logs: no error is swallowed or replaced by a silent default; the state change the task names is logged where it happens.
3. Tests: tests are added or changed so the task's new behavior is checked.
4. No leftovers: no dead code, unused strings, fields, settings rows or branches the change made obsolete; comments are one short line; no versioned names.

Answer one line per diff, in the order given: `<diff id> <p1> <p2> <p3> <p4>`. No other text.
