# Bug 1022: the wide comparison of rules says two things with one exit

## Status

- **State:** Draft. Read, not designed.
- **Severity:** Low. The defect is the wide comparison's (`native/conformance/record/py/wide_rules.py`), which no adopter runs, and it is no false pass: either half that differs is red.
  Its cost is a red run that does not say which half it is red by, so a run on another machine than the one the counts were recorded on can be red for that machine's sake
  ([bug 1021](./1021-the-wide-comparisons-venvs-are-what-one-machine-could-build.md)) and reads like a defect of the engine.
- **Origin:** self-found · the review of the workflow `py-wide` (task 65 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)), 2026-12-26
- **Reported:** 2026-12-26

## Symptom

`wide_rules.py compare` compares two things:

1. **The engine against the evaluator**, rule by rule, and what Python has on a cycle as it loads a project, and the names of the standard library. Both sides read the same files of the same venv, so no
   machine's venvs can move this half. A difference is a defect of the engine or of the evaluator.
2. **Both against the counts `wide-expected.json` holds**: each rule's examined, findings and causes, what loads, the installed packages judged as projects, the names asked. These were recorded on one machine, and
   move with every change to the engine and with what a venv holds.

Either half sets the same flag, and the command ends `1` for both:

| what differs                                                       | half | where, in `compare` and `judged`                           |
| ------------------------------------------------------------------ | ---- | ---------------------------------------------------------- |
| a rule's receipt (`DIFFER`), or one side refuses or does not judge | 1    | `judged`: `out["failed"] = True`                           |
| what Python loads on a cycle against the engine (`DIFFER`)         | 1    | `judged`: `out["failed"] or bool(differ)`                  |
| a name of the standard library answered wrongly (`WRONGLY`)        | 1    | `compare`: `failed or bool(wrongly)`                       |
| what loads, against the recorded counts                            | 2    | `compare`: `expected.get("loads") != loads`                |
| the installed packages as projects, against the recorded counts    | 2    | `compare`: `was != said`                                   |
| the names asked, against the recorded counts                       | 2    | `compare`: `expected.get("names", {}).get(minor) != asked` |
| each rule's counts, against the recorded ones                      | 2    | `compare`: `held.get(minor) != now`                        |

So the first half does fail by itself, apart from the second, and so does the second, apart from the first: a run in which the engine and the evaluator agree on every line is red by one stale count. That was
the run of 2026-12-26 on `eess-py` at 6cb34f89: 192 lines agree, six counts of cycles differ, exit 1. Which half a red run is red by is read from what it printed (a line with `DIFFER` or `WRONGLY`, or one
that begins "the counts differ", "the packages differ", "what loads differs", "the names asked differ"), not from its exit.

The job also takes each venv as it finds it: `project_at` asks `venv_of(...)` for its interpreter and reads no fingerprint. `wide_resolve.py compare` refuses a venv made from other inputs; this command does not.

## Root cause

One `failed` for both halves in `compare`, and one exit code.

## What would close it (not built: the smallest change, for a decision)

In `compare`, two flags where there is one, and an exit for each: `1` where the engine and the evaluator differ (with or without the counts), `3` where only the recorded counts differ. About ten lines, and no
answer changes. A caller that knows its venvs are the recorded ones treats `3` as red, as today; the workflow, on a runner whose venvs are not known to be, would report `3` as a warning with the counts it
found and be red by `1` alone.

For "known to be the recorded ones", a digest of what each venv holds (the names of its `*.dist-info` folders, whether it is bare, the extras that did not install), recorded in `wide-expected.json` beside the
counts by `--update` and compared first: where it is the recorded one the counts bind, where it is not the run says so by name and holds the first half only. That is a second change, and needs a recording.
Never the other way round: a digest that differs must be printed, and where `CI` is not set it stays red, so that the machine the counts are recorded on cannot pass with them unheld.

## Verification

Not fixed. When it is: `compare` with each of the seven rows above made to differ alone (the comparison's parts stood in for, so no project is judged) ends `1` for the first three and `3` for the last
four, and `1` where one of each differs; then one whole run on the recording machine, green.
