# Bug 0762: the random projects of names make one Python cannot run

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-flakes`: what a `*` import of a made module gives is every name it binds, a module too, and a project Python cannot run is said to be the maker's fault, by its seed.
- **Severity:** Low — no verdict of the engine is wrong. But the random comparison that CI runs stops with a traceback on such a project,
  where it should say what differs, and it does so at a random seed.
- **Origin:** self-found · the random projects of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), seed 660079286, beside the fixes of the trial on a workspace
- **Reported:** 2026-12-17 · **Fixed:** 2026-12-18

## Symptom

`random_rules.py` stops in `names_compared` with a `CalledProcessError`: the program `ran_as_named` runs raises
`AttributeError: module 'mid' has no attribute 'getenv'` in `pack/outer.py`, line 10 (`mine0 = mc2.getenv`). One project of
1,600 does this.

## Reproduction

```bash
python3.12 native/conformance/record/py/random_rules.py python3.12 --projects 1600 --seed 660079286 --only-names
```

Project 832 of the names. Made alone: `random_names.write(<folder>, "660079286-832")`, then `runs/start.py`'s `main()`.

## Root cause

What a made module gives another was recorded without the names it binds to a module (`write` in
`native/conformance/record/py/random_names.py`). But Python's `*` takes every name a module binds that does not start with an
underscore, a module too. In a project that binds names twice (`rebinds`), `pack/inner.py` takes `mc2` from `mid` (the module
`os`), then binds it again by `import mid as mc2`. `pack/outer.py` takes `mc2` from `mid`, then `*` of `pack.inner`: Python gives
it the module `mid`, and the maker still held `os`, so it wrote `mc2.getenv`.

[Bug 0770](./0770-eess-py-s-random-projects-of-names-can-make-one-that-python-cannot-run.md) is the same fault by another seed.

## Fix

- `random_names.py`: what a `*` import of a module gives is every name it binds, a module among them, and the importer holds
  each as what it is. A name is still taken by its name (`from m import x`) only where it is no module, and `__all__` still lists
  none, so every draw of the maker is as it was but for what a module holds after such a `*`.
- `random_rules.py` (`named`): where Python cannot run a project of the names, the run says so as the maker's fault, not the
  engine's, with the project's seed and how to make it again: one difference among the others, never a traceback.

What the maker makes, counted by each of its makers over 1,600 projects (seed 1600) before and after: each of the 172 shapes it
made before still occurs, at about the same count (`from N import *` 2,230 and 2,224; a held name bound again to a module, 143
and 143), and two more occur: a `*` import that gives a module (302), and `from .m import x as own` (1). Run by Python, 100,000
projects of the maker (twenty seeds, 5,000 each) all run.

## Verification

- [x] Red test written first: seeds `718001-1205` and `660079286-832`, made and run by Python, raise `AttributeError` on the maker
      as it was and run on the fixed one; through `named`, the maker as it was now gives the report by its seed, not a traceback.
- [x] done-otherwise: project 832, made and run by Python, runs, and so does `named` on it; the command over all 1,600 projects was
      not run, for heavy runs are CI's on this machine (the owner's decision of 2026-12-18). 107 runs of the step as CI runs it, on 107 fresh
      seeds, met no project the maker got wrong.

Deferred: none
