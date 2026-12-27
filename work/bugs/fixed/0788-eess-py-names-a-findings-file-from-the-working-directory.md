# Bug 0788: eess-py names a finding's file from the working directory

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-align-1`: a finding names its file by its absolute path, as
  eess-ts's and eess-md's do, and the kernel's report writes it from the working directory, as it does theirs.
- **Severity:** High (latent). Nothing reads it wrong today; the day `--changed` or a `diff` option reaches eess-py
  (tasks 45 and 88 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), every
  eess-py finding would be dropped and the run would go green: a fail-open.
- **Origin:** self-found · the audit of eess-py against the family of 2026-12-18 (its item 4)
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-18

## Symptom

A finding's `file` was its path from the request's working directory, spelled as the project's root was written:
`src/a.py` under `project(".")`, `./src/a.py` under `project("./")`, `src/../src/a.py` under `project("src/..")`. The
kernel's diff filter (`DiffFilter`, `native/crates/eess-kernel-native/src/diff_aware.rs`) keeps a finding whose file
is among the changed files, which it reads as absolute paths; it kept none of eess-py's.

## Reproduction

`native/crates/eess-py-native/src/judge.rs`'s test `the_kernels_diff_filter_keeps_a_finding_of_a_file_that_changed`:
a rule with findings in `app/a.py` and `app/b.py`, and the kernel's filter told that `app/a.py` changed. On the
branch before the fix it kept none (`left: []`).

## Root cause

`project.rs`'s `from_cwd` wrote each file from the working directory by joining strings, and every finding took that
path as its `file`. The family names a finding's file absolute (every recorded eess-md and eess-ts case), and the
kernel builds on it: its report writes the file from the working directory (`paths::relative`), its diff filter
compares absolute paths, and `DiskWaivers` reads the file where it lies.

## Fix

A finding's `file` is the file's absolute path (`project::named`), for a condition's finding, a cause, a cycle's and
a folder that cannot be read; what a message says of a file, and an element that is a path, stay written from the
working directory, as a person reads them. The report prints what it printed: the kernel writes the absolute path
from the working directory, as it does eess-ts's. `.violations()` and `--format json` give the absolute path, as
eess-ts's do; a `.excluding()` text matches a file only by the path the finding names, so a file is waived by a
pattern (task 80) or a module by its name.

No recorded case changed. The recordings, and the verdicts written by hand, name each file from the fixture, as the
report writes it and as the reference evaluator writes it; the rule cases, the laws and the random comparison now
see that each finding of the engine's names an absolute and normal path (no `.` or `..` part, as the diff
filter compares it string to string; the enforcement review's F3), then write it from the working directory with the
kernel's own function before they compare (`tests/written/mod.rs`, `record/py/wide_resolve.py`), so a finding named
any other way fails them.

## Verification

- [x] Red test written first: the test above, red on the branch before the fix.
- [x] A sabotage row: "rule: a finding names its file from the working directory" (`tests/sabotage.py`), red.
- [x] The rule cases, laws and runs, the random comparison, the seam's tests and eess-py's tests.

Deferred: the selection's file (`.select()`'s elements still name it from the working directory) → task 103 of
[plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md).
