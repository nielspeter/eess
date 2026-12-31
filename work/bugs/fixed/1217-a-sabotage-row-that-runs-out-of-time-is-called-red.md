# Bug 1217: a sabotage row that runs out of time, or whose run breaks, is called red

## Status

- **State:** Fixed: a row is red only by a test that failed or a comparison that differs, and by its name; any other end of its run is no answer, and the matrix then ends in an error
- **Severity:** Medium: an instrument of ours that says more than it saw; it ships to nobody, and no check on GitHub rested on it
- **Origin:** met · 2026-12-31, two rows of [bug 1277](./1277-py-a-body-that-reads-its-own-definitions-reads-what-is-around-it.md)'s, asked of the whole matrix on a busy machine
- **Reported:** 2026-12-31 · **Fixed:** 2026-12-31

## Symptom

```text
baseline green (1687 s)
red: ran past 600 s               712.1 s  own: why a body's own may be another is said of what is around it
red: ran past 600 s               733.9 s  walk: a read holds no more than its whole name
2 of 2 rows red
```

`native/crates/eess-py-native/tests/sabotage.py` breaks one rule of the engine at a time and says which of them no test holds. These two rows ended in no test that failed: the same tests on the untouched code took 1687 s, and a command of a row had 600 s.
Both rows had survived a smaller run before. The last line says that they are held, and the exit code is 0.

## Root cause

Two ends of a run were taken for a red:

- **Out of time.** `LONGEST = 600` was written so that a row that never ends stops. The number is the same on every machine, and nothing compared it with what the tests take there.
- **No test named.** Whatever ended in an exit code other than 0 and was not "could not compile" was a red: of a disk that is full, or of a process that was killed, the matrix said `red: red`.

A row that did not build was counted with those that survived, so it was never a red.

That is [ADR-016](../../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)'s rule, broken by a tool of our own: running out may limit what is known, and never decide which way the answer falls.

## How far it reaches

- GitHub runs the file with `--check` alone, which runs no row. No check there rested on a red of this kind.
- Of the logs that were still kept on the machine that ran the matrix, one has "ran past": the one above.
- Logs that are gone can be asked by nobody. A "red" in an older record is a claim whose log is not kept: whoever builds on one asks the row again.
- `--sabotage` of eess-md's engine (`native/crates/eess-md-native/src/sabotage.rs`) is another thing: a switch of the gate's own binary, with no run of tests under it and no limit of time.

## Fix

- A row is red by what names it: a test that panicked, that ran out of its stack or that the harness lists as failed, or a comparison of recorded cases that differs. Its line has that name.
- Any other end is `NO ANSWER`, with why: it ran past its time, it did not build, or its run ended with no test named (with the last line that it printed).
- The rows that survived and those without an answer are counted apart and named in the last line. The exit code is 0 only where every row is red.
- The time comes from the same run: four times what the baseline took, and never under 600 s. A row that never ends still stops.

Shown with a stand-in for `cargo` and a limit of one second, by three rows: one whose tests pass and take three seconds, one that a test catches, and one whose run ends as the disk is full.

|                         | before                                             | after                                                          |
| ----------------------- | -------------------------------------------------- | -------------------------------------------------------------- |
| slow, and no test fails | `red: ran past 1 s`                                | `NO ANSWER: ran past 1 s`                                      |
| a test fails            | `red: names::tests::whole: assertion failed: held` | the same                                                       |
| the disk is full        | `red: red`                                         | `NO ANSWER: no test named, exit 101: error: failed to write …` |
| the last line           | `3 of 3 rows red`                                  | `1 of 3 rows red; 2 NO ANSWER: …`                              |
| exit code               | 0                                                  | 1                                                              |

## Tests

`self_check` in the same file, which `--check` runs on every pull request: a run that ends in each of these ways, the one out of time by a real process that is stopped, and the time that a quick baseline and a slow one give.
