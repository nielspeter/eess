# Bug 0762: the random projects of names make one Python cannot run

## Status

- **State:** Draft
- **Severity:** Low — no verdict of the engine is wrong. But the random comparison that CI runs stops with a traceback on such a project,
  where it should say what differs, and it does so at a random seed.
- **Origin:** self-found · the random projects of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), seed 660079286, beside the fixes of the trial on a workspace
- **Reported:** 2026-12-17

## Symptom

`random_rules.py` stops in `names_compared` with a `CalledProcessError`: the program `ran_as_named` runs raises
`AttributeError: module 'mid' has no attribute 'getenv'` in `pack/outer.py`, line 10 (`mine0 = mc2.getenv`). One project of
1,600 does this.

## Reproduction

```bash
python3.12 native/conformance/record/py/random_rules.py python3.12 --projects 1600 --seed 660079286 --only-names
```

Project 832 of the names.

## Root cause

Not looked into. `random_names.py` is meant to make projects that run, and this one reads a name of a module that the module does not
bind when it is read. The maker is as it was at d127ad2f.

## Fix

Not designed: either the maker leaves that read out, or `names_compared` reports such a project as one the maker got wrong, with its
seed, rather than stop.

## Verification

- [ ] The command above runs to its end
