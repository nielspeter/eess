# Bug 1022: the wide comparison of rules does not know whose venvs it reads

## Status

- **State:** Draft. Read, not designed.
- **Severity:** Low. The defect is the wide comparison's (`native/conformance/record/py/wide_rules.py`), which no adopter runs, and it is no false pass of the engine: a difference between the engine and the
  evaluator is red on every machine. Its cost is that the recorded counts bind only on the machine they were recorded on, and by nothing the command checks: on a runner they are a warning, so a count that an
  engine change moved is not red there.
- **Origin:** self-found · the review of the workflow `py-wide` (task 65 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), 2026-12-26
- **Reported:** 2026-12-26

## Symptom

`wide_rules.py compare` compares two things, and since 2026-12-26 ends differently for each (`test_wide_rules.py`):

1. **The engine against the evaluator** (exit 1): a rule's receipt, what Python has on a cycle as it loads a project, the names of the standard library. Both sides read the same files of the same venv, so no
   machine's venvs can move this half.
2. **Both against the counts `wide-expected.json` holds** (exit 3 where only they differ): each rule's examined, findings and causes, what loads, the installed packages judged as projects, the names asked.
   These move with every change to the engine, and with what a venv holds, which is the machine's
   ([bug 1021](./1021-the-wide-comparisons-venvs-are-what-one-machine-could-build.md)).

The command takes each venv as it finds it: `project_at` asks `venv_of(...)` for its interpreter and reads no fingerprint (`wide_resolve.py compare` refuses a venv made from other inputs; this command does
not), and nothing records what the venvs held when the counts were recorded. So a run cannot say whether a count differs because the engine changed or because its venvs are not the recorded ones. The workflow
`py-wide` therefore treats exit 3 as a warning on a runner: right for the machine's sake, and too weak for the engine's.

## Root cause

The counts are recorded with nothing beside them that says what they were counted over.

## What would close it (not built)

A digest of what each venv holds (the names of its `*.dist-info` folders, whether it is bare, the extras that did not install), recorded in `wide-expected.json` beside the counts by `--update`, and compared
before the counts. Where it is the recorded one, a count that differs ends 1: the engine moved it. Where it is not, the run names the venvs that differ and holds the first half only, as exit 3 does today.
Never the other way round: a digest that differs is printed, and is red where `CI` is not set, so that the machine the counts are recorded on cannot pass with them unheld. It needs a recording, so it goes
with the one after the change to the engine that is in flight; with that bug closed the digest is the same on every machine and the counts bind everywhere.

## Verification

Not fixed. When it is: in `test_wide_rules.py`, a count that differs over the recorded digest ends 1, and over another digest ends 3 and names the venv; then one whole run on the recording machine, green,
and one on a runner.
