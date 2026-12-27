# Bug 0790: the runs law is red where two runs read one file as two modules

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-flakes`: a cycle's link that one order of the roots reads as known and another does not is said to turn on which root comes first, as the import rules say it.
- **Severity:** Low. The random step of CI goes red on it: once in 107 runs of the branch that fixed
  [bug 0762](./0762-the-random-projects-of-names-make-one-python-cannot-run.md). The engine's words were wrong, and the law was right to
  go red: each cause named a reason that Python shows false.
- **Origin:** self-found · the proof of [bug 0762](./0762-the-random-projects-of-names-make-one-python-cannot-run.md)'s branch, the
  random step of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) run 107 times: seed 448272169, project 39
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-18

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

Python decides it. With `rooted` before `rooted/libs` on the path, `import yaml.core` finds `rooted/yaml/core/__init__.py`; with
`rooted/libs` first, it raises `ModuleNotFoundError`. That holds in each of the two runs. So "no root and no folder of the environment's
path holds `yaml.core`", which each run said alone, is false, and so is "only another run of pytest finds `yaml.core`", which each said in
the request of the runs: its own run finds it, under one order of its roots.

`Cycles::depend` (`native/crates/eess-py-native/src/cycles.rs`) reads an import under each order of the roots and kept "the first by its
words" of their reasons. Under the order that finds nothing, the reason is that nothing holds the module, or, with runs, that only another
run does. Under the other order the import is known and gives no reason, so the reason of the one order was said as if it held of all.
The reference evaluator read it alike (`Cycles.depends` in `native/conformance/record/py/rules.py`). The import rules already say it
otherwise (`Conditions::say` in `src/imports.rs`): orders that answer differently are said by `turns_on_the_roots`, "it is … or …, by
which root comes first".

## Fix

The import rules' way, applied to the cycles: where one order reads the import as known and another does not, the reason is
`turns_on_the_roots`. Where every order has a reason, the first by its words, as before. Engine and evaluator alike; nothing new is
named. In the request of the runs, both causes then have the same words, and are one cause, as the law's combination by hand makes them.

## Verification

- [x] Red test written first, by Python: the set `cycles`, `fixture/ordered` (`one/user.py` imports `lib.core`, which only `two` holds,
      and which imports `user`): with `one` first Python raises, with `two` first it runs the cycle. The rule "a module found by one order of
      the roots and not by the other, leading back" is a cause "by which root comes first" by hand; the evaluator as it was said "no root and no
      folder of the environment's path holds `lib.core`", and the engine with its fix taken out breaks the case (the row below). Recorded on 3.12 to 3.15, no other answer changed. Sabotage row "cycles: of orders
      that read an import otherwise, one's reason is said".
- [x] The project above breaks no law (`--seed 448272169 --number 39`: 0 of 6 rules differ).

Deferred: none
