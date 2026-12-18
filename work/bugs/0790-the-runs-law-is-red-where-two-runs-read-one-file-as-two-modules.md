# Bug 0790: the runs law is red where two runs read one file as two modules

## Status

- **State:** Draft
- **Severity:** Low. The random step of CI goes red on it: once in 107 runs of the branch that fixed
  [bug 0762](./fixed/0762-the-random-projects-of-names-make-one-python-cannot-run.md). Whether a verdict of eess-py is wrong, or the law's
  combination by hand, is not decided.
- **Origin:** self-found · the proof of [bug 0762](./fixed/0762-the-random-projects-of-names-make-one-python-cannot-run.md)'s branch, the
  random step of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md) run 107 times: seed 448272169, project 39
- **Reported:** 2026-12-18

## Symptom

The law of a project's runs (task 97, `runs_broken` in `native/conformance/record/py/random_rules.py`) is broken for two rules of
project 39, `beFreeOfCycles` among them: "the runs' findings are not the runs' own alone", the one finding
line 1 of `rooted/tests/a/space/__init__.py`, element `space`, "what `import yaml.core as core` imports is not known: no root and no folder of
the environment's path holds `yaml.core`".

The file is in two runs: the project's (roots `rooted/libs`, `rooted`), where it is the module `tests.a.space`, and the run of
`rooted/tests/a`, where it is `space`. In the one request of the runs, each run says a cause of its own:

- `tests.a.space`: "only another run of pytest finds `yaml.core` (the run from `rooted/tests/b`, `rooted/tests/a`)"
- `space`: "only another run of pytest finds `yaml.core` (the run from `rooted`, `rooted/tests/b`)"

Asked alone, each of the two runs says "no root and no folder of the environment's path holds `yaml.core`", so each names as a run
that finds it a run that, alone, says it finds none. By hand the law makes the two one cause (`as_alone` gives them the same words,
and a later run's cause is dropped where an earlier run said those words of that line), and the request keeps both, for their words
differ.

## Reproduction

```bash
python3.12 -I native/conformance/record/py/random_rules.py python3.12 --seed 448272169 --number 39 --keep <folder>
```

23 seconds. `yaml` is a package under `rooted/libs` (without `core`) and under `rooted` (with `core/__init__.py`), and
`rooted/tests/b` holds `yaml/core.py`: which `yaml` a run finds turns on the order of its roots.

## Root cause

Not looked into. Either the request's words for a cause another run answers name a run that finds the module under some order of
its roots, where the run alone, under the order the cause is read in, finds none (the engine); or the law's combination by hand
cannot tell two such causes apart once `as_alone` has written them as one (the law). Which one is a decision.

## Fix

Not designed.

## Verification

- [ ] Red test written first
- [ ] The project above breaks no law
