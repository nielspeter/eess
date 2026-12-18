# Bug 0796: eess-py's held project is handed out after its files changed

## Status

- **State:** Fixed — 2026-12-18, by [plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)'s
  piece 4, on `eess-py-reads`; reproduced by
  [spike 0786](../../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md).
- **Severity:** High — a false green. A long-lived process (pytest's loop modes, an IDE's test runner,
  a notebook, a watch) judges a project as it was when first read: a file edited between two checks
  of one handle is not read again, and a finding it makes is not given.
- **Origin:** self-found · the audit of eess-py against the family (item 1), reproduced by
  [spike 0786](../../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md)
- **Reported:** 2026-12-18

## Symptom

`judge::Held` (`native/crates/eess-py-native/src/judge.rs`) keeps the last four `Project`s a handle
read, keyed by what they were read with (the working directory, the `project()` call, the roots, the
Python), and hands one back with no check that any file changed. Its comment assumes "a handle is a
run's, over files that do not change meanwhile". The Python runtime keeps one engine handle per
`Project` object (`_runtime.py`, `Project.engine`), and a rule file holds that object at module level,
so `Project.clear()` is the only way to see a change.

## Reproduction

[Spike 0786](../../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md)'s `test_reads_once.py`, on `eess-py` at ab9407d1:

1. Make a workspace of three members (`alpha`, `beta`, `gamma`), `runs="members"`, and three rules
   that each member imports no other.
2. Judge the rules once through `rule.violations()`, on one `Project`.
3. Edit `packages/alpha/src/alpha/util.py` to `import beta`, wait 2.2 s, and judge `alpha`'s rule
   again on the same `Project`.

The second judgement gives no finding. A fresh `Project` gives one. A file made in a folder the read
listed (`gamma/extra.py` importing `alpha`) is missed the same way.

## Root cause

The kept project has no record of what its read depended on, so nothing can say it no longer holds.
eess-ts met the same in
[bug 0720](./0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md) and
closed it with a recorded read: every path asked through one door, each with its stamp, and the read
handed out only while each is as it was.

## Fix

[Plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md): eess-py reads
through the kernel's door, moved from eess-ts (piece 1). Its held reads are a kernel `BoundedMap`,
each handed out only while `fingerprint().holds()`, checked once per rule request (piece 4).

## Verification

`packages/py/tests/test_held_reads.py`: through `rule.check()` from Python, each case judged on the
held `Project` and on a fresh one after a change on the disk, which must agree, and the change must
alter the fresh answer:

- a file edited;
- a file made at a path the resolver probed;
- a file removed;
- a folder renamed;
- a link retargeted (in the project's folder: a test cannot change the interpreter's
  `site-packages`, and a link there is read through the same door);
- an edit within two seconds of the read, which is never answered from it.

On today's engine (the preview wheel built before the plan), the edit, the rename and the edit within
two seconds are red: 3 of 6. The other three pass there, because today's resolvers read the disk
afresh for each rule; they guard the read the plan now keeps. With the check skipped in the new code
(the held read always handed out), all six are red. With the check, all six are green.

`native/crates/eess-py-native/tests/reads_once.rs`: a handle bounded below one project's read, asked
of two projects in turn, answers as a fresh handle each time and keeps only the last read; within the
bound, both. The same file's read count settles its fixture first and counts the handle's reads: one
for three rules, and three (red) with the check made always to fail.

`native/crates/eess-seam/tests/py_held.rs` had pinned the defect: it held that a file changed between
two judgements of one handle was "kept until cleared". It now settles its fixture, so the read is kept,
and holds that the changed file is read again on the same handle and kept again; `clear()` still
forgets the read.

What this closes is the engine's held read. The roots, the runs and the interpreter's environment that
the Python host derives are kept by the `Project` until `clear()`, unchecked, and give a false green
after a `.pth` is removed or a member's source root changes: that is
[bug 0797](../0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md), and `_runtime.py` and
eess-py's README say so.
