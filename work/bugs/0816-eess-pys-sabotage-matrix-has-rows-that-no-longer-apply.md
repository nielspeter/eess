# Bug 0816: eess-py's sabotage matrix has rows that no longer apply

## Status

- **State:** Draft — found building [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 44, measured on `origin/eess-py` at `5d367475`.
- **Severity:** Medium — the matrix cannot be run whole. Its runner stops before the first row when any
  row it is asked for does not apply exactly once (`row does not apply once`), so a run of every row
  ends at once with exit 2, and a row whose code changed tests nothing until it is written again. A
  run of chosen rows (a substring) still works, which is how task 44's rows were run.
- **Origin:** self-found · building [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 44
- **Reported:** 2026-12-19

## Symptom

Of the 824 rows of `native/crates/eess-py-native/tests/sabotage.py` on `origin/eess-py`, 28 name a text that is no
longer in their file, among them `a link not followed`, `walk: a folder left out walked`,
`runs: the walk reads the shared roots alone` and `runs: a run of no folder read`.

## Reproduction

Load the matrix's `ROWS` and count each row's text in its file, as the runner does before its baseline:
28 rows count 0. `runs: the walk reads the shared roots alone` looks for
`let project = held.project(cwd, &rule.project, &every, version)?;`, which `judge.rs` writes
`let (project, reading) = held.project(…)` since [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md).

## Root cause

The rows were written against the code before the changes of [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) and the bugs fixed beside it, and
the matrix is a tool run by hand, not a CI job, so nothing ran it whole after them.

## Fix

Not decided: each of the 28 written again against the code it breaks, and each run red once; and
whether something cheap should check that every row applies (the runner's own check, run without the
build, in CI).

## Verification

- [ ] Every row applies once on the branch, and the rows written again are each red.
