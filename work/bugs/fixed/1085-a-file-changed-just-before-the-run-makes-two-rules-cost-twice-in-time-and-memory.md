# Bug 1085: a file changed just before the run makes two rules cost twice in time and memory

## Status

- **State:** Fixed — the peak on 2026-12-28, on `fix-eess-py-read-once-a-run`; the time on 2026-12-31, on `a-young-stamp-is-settled-by-bytes`, by [plan 1102](../../plans/completed/1102-a-young-stamp-is-settled-by-what-the-path-holds.md).
- **Severity:** Medium: a cost, never a verdict. A rule file of two rules run right after a file of the project changed took about twice the time and twice the peak memory of the same run a few seconds later (1,743 MB against 893 MB on 3,001 generated files). It is the run a coding agent makes after each edit, and the one CI makes after a checkout.
- **Origin:** self-found · measuring [bug 1083](./1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md), 2026-12-28
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-31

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

Read 2026-12-28 by [spike 1074](../../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md), which
ran the reproduction above as written and counted the engine's work.

- **The time is the kernel's rule for a read that cannot yet be trusted, working as decided.** A read that began less than
  two seconds after a file it depends on changed never holds (`Fingerprint::holds`, the racily-clean rule), so the next
  rule reads the whole project again, and each rule after it, until one begins two seconds after the change. Everything
  is done again for each of them: five rules right after a change read the project five times, parse its files five
  times and work out its imports five times. It is not "twice": the run ends about two seconds after the change and one
  read later, whatever its size (14 rules over 200 files: 2.49 s for 0.64 s at rest). A rule file of one rule never asks
  again, so it does not pay.
- **The peak is a second thing.** The handle makes the new read before it lets the old one go, so two reads of the
  project are held at once.

## Fix

**The peak first, then the time.**

- **The peak, built 2026-12-28 on `fix-eess-py-read-once-a-run`.** The handle lets the read that does not hold go before it
  makes the next (`Held::project`), so two reads of one project are never held at once. The kernel's `BoundedMap` gains
  the way to let one entry go under its key (`let_go`); a key kept again after arrives again at the next trim, as a
  replaced entry does. **Nothing of trust changes:** the read that is let go is one the handle had already refused to
  hand out, and it is only ended sooner; every rule still reads the project again inside the window, and what it is judged
  on is what it was. Each read of a process is counted where it is made and where it ends
  (`eess_py_native::disk::most_held_at_once`), for the test.
- **eess-ts and eess-md do not gain by the same line, and need none of their own as far as the code says.** eess-ts keeps
  a shared project by a weak reference (`loading.rs`, `shared_read`): the registry holds no read alive, so the one that no
  longer holds ends when its last rule lets it go. eess-md's parses are kept by their text and its corpus by its ticket;
  neither is refused by the window. Measured 2026-12-31: eess-ts holds 383 MB in the window where it holds 356 MB at rest.
- **The time, decided 2026-12-28 from
  [spike 1074](../../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md)'s options:** the rule
  stays, for a green may never rest on a stamp that cannot be trusted
  ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md), [ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md),
  and [bug 0831](./0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md) chose so on
  purpose). One read for one run, whatever its stamps, is refused. The cure is to settle a young stamp by what the path
  holds, as git does, which is a design to be reviewed before it is built:
  [plan 1102](../../plans/completed/1102-a-young-stamp-is-settled-by-what-the-path-holds.md). Until then the pages said what the
  first run after a change costs.
- **The time, built 2026-12-31.** The kernel's door keeps a SHA-256 of each answer it gave of a path that had changed less than two
  seconds before the read, and the check asks again and compares. The read made just after a change is kept while every path is what
  it was, for eess-py and eess-ts alike. What a pass may rest on is part 5 of
  [ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md), which the owner accepted on 2026-12-30. What the Python host stamps
  itself is still derived again in the window: [bug 1229](../1229-py-the-roots-are-derived-again-for-each-rule-just-after-a-change-of-pyproject.md).

## Verification

- [x] The cause is read and written here ([spike 1074](../../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md)).
- [x] Red test written first, for the peak: three rules right after the files are written never hold two reads of the
      project at once (`native/crates/eess-py-native/tests/one_read_held.rs`). Red before the fix: two held at once.
      It also holds what stays: three rules, three reads. The kernel's `let_go` has its own test in `bounded.rs`.
- [x] The table above again, for the peak: the peak after a change is the peak at rest. The reproduction as written,
      eess-py 1.0.0 from PyPI and a wheel of the branch in turn, twice, Python 3.13, at a load of 8 on 12 cores:

      | run of `one.py`           | released, wall | peak     | the branch, wall | peak   |
      | ------------------------- | -------------- | -------- | ---------------- | ------ |
      | files at rest             | 2.8 to 3.5 s   | 894 MB   | 2.9 s            | 895 MB |
      | right after `touch pkg/m1.py` | 5.2 to 5.7 s | 1,743 MB | 6.1 to 6.3 s     | 895 MB |
      | the run after it          | 3.0 to 3.5 s   | 894 MB   | 3.0 to 3.9 s     | 895 MB |

- [x] The time: a run of two rules right after one file changed reads the project once. Red before the fix, three reads for three
      rules, and now one (`native/crates/eess-py-native/tests/one_read_held.rs`; for eess-ts, `a_projects_list_is_kept_while_its_read_holds`
      in its engine's `loading.rs`). The two rules over 3,000 modules above, 1.4.0's last candidate and the branch in turn, five times
      each, medians: right after `touch pkg/m1.py` 5.60 s before and 3.24 s now, at rest 3.20 and 3.05 s.

Deferred: none
