# Bug 0796: eess-py's held project is handed out after its files changed

## Status

- **State:** Open — reproduced by [spike 0786](../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md);
  fixed by [plan 0795](../plans/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)'s piece 4.
- **Severity:** High — a false green. A long-lived process (pytest's loop modes, an IDE's test runner,
  a notebook, a watch) judges a project as it was when first read: a file edited between two checks
  of one handle is not read again, and a finding it makes is not given.
- **Origin:** self-found · the audit of eess-py against the family (item 1), reproduced by
  [spike 0786](../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md)
- **Reported:** 2026-12-18

## Symptom

`judge::Held` (`native/crates/eess-py-native/src/judge.rs`) keeps the last four `Project`s a handle
read, keyed by what they were read with (the working directory, the `project()` call, the roots, the
Python), and hands one back with no check that any file changed. Its comment assumes "a handle is a
run's, over files that do not change meanwhile". The Python runtime keeps one engine handle per
`Project` object (`_runtime.py`, `Project.engine`), and a rule file holds that object at module level,
so `Project.clear()` is the only way to see a change.

## Reproduction

Spike 0786's `test_reads_once.py`, on `eess-py` at ab9407d1:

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
[bug 0720](./fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md) and
closed it with a recorded read: every path asked through one door, each with its stamp, and the read
handed out only while each is as it was.

## Fix

[Plan 0795](../plans/0795-eess-py-reads-each-file-once-through-the-kernels-door.md): eess-py reads
through the kernel's door, moved from eess-ts (piece 1). Its held reads are a kernel `BoundedMap`,
each handed out only while `fingerprint().holds()`, checked once per rule request (piece 4).

## Verification

Red first through `rule.check()` from Python, each answer against a fresh handle's: a file edited,
a file made at a probed path, a file removed, a folder renamed, a link retargeted in
`site-packages`, an edit within two seconds of the read, and a bound lowered to one project.
