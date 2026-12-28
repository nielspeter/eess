# Bug 1085: a file changed just before the run makes two rules cost twice in time and memory

## Status

- **State:** Draft. Measured on eess-py 1.0.0 as released (from PyPI, Python 3.13), on a generated project, five times in two sessions. Recorded as seen: the cause is not read from the code.
- **Severity:** Medium: a cost, never a verdict. A rule file of two rules run right after a file of the project changed took about twice the time and twice the peak memory of the same run a few seconds later (1,743 MB against 893 MB on 3,001 generated files). It is the run a coding agent makes after each edit, and the one CI makes after a checkout.
- **Origin:** self-found · measuring [bug 1083](./1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md), 2026-12-28
- **Reported:** 2026-12-28

## Symptom

The generated project and `one.py` (two import rules, one `project(".")`) of
[bug 1083](./1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md). Each line is one run of
`/usr/bin/time .venv/bin/eess check one.py`, in the order made, on a machine busy with other work (so the times are to
be read against each other, the peaks as they are):

| before the run                                 | wall   | peak memory |
| ---------------------------------------------- | ------ | ----------- |
| the 3,001 files written, seconds before        | 11.2 s | 1,744 MB    |
| nothing, files at rest                         | 6.8 s  | 893 MB      |
| `touch pkg/m1.py` (one module of 3,000)        | 10.3 s | 1,741 MB    |
| nothing                                        | 5.1 s  | 893 MB      |
| `touch pyproject.toml`                         | 9.4 s  | 1,743 MB    |
| nothing                                        | 5.7 s  | 893 MB      |
| `touch one.py` (the rule file, in the project) | 13.2 s | 1,741 MB    |

A rule file of one rule, run right after `touch pkg/m1.py`: 7.2 s and 893 MB. So it is the second rule that pays.

In the first session, on a quiet machine, the first run after the files were written took 5.2 s and 1,743 MB, and the
later ones 2.8 s and 2.1 s with 893 MB.

**Seen in use, 2026-12-28.** The adoption of eess-py 1.0.0 in a second Python adopter's project met it on every first run
after an edit or a checkout: 3.1 to 3.9 s and 175 MB, against 1.1 s and 139 MB for the run after it (its figures, 14
rules over about 200 files; not measured here).

## Reproduction

The commands of [bug 1083](./1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md), then:

```bash
t() { /usr/bin/time -f "%e s, %M KB" .venv/bin/eess check one.py --format terminal 2>&1 | tail -1; }
t; touch pkg/m1.py; t; t
```

The second of the three lines is about twice the first and the third.

## Root cause

Not read. What is seen: after a change to one file of the project, to its `pyproject.toml` or to the rule file where
it lies in the project, the second rule of a rule file costs what the first does, and the peak is that of two reads
held at once; a few seconds later it costs next to nothing. The engine's handle says of what it keeps that a "read is
handed out again only while it holds, checked once for each rule" (`Held`,
`native/crates/eess-py-native/src/judge.rs:1639`), and
[bug 0831](./fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md) measured a like cost
for the roots within 2 s of a change. Whether this is that window, for the read of the files, is for whoever takes it
to establish.

## Fix

Not designed. Two things to decide once the cause is read: whether a read that cannot yet be trusted has to be made
again for each rule of one run, and whether the earlier read has to be held while the next is made (the peak). It
belongs with group A of [plan 1062](../plans/1062-eess-py-after-its-first-release.md).

## Verification

- [ ] The cause is read and written here.
- [ ] Red test written first: a run of two rules right after one file changed reads the project once (the handle's count of reads); red today if the cause is as supposed.
- [ ] The table above again: the peak after a change is the peak at rest.

Deferred: none
