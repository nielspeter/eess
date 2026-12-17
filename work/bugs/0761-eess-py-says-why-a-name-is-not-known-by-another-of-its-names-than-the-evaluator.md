# Bug 0761: eess-py says why a name is not known by another of its names than the evaluator

## Status

- **State:** Draft
- **Severity:** Low — words alone: both make the same call a cause. But the random comparison that CI runs is red on such a
  project, about one in 1,600.
- **Origin:** self-found · the random projects of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), seed 709203967, beside the fixes of the trial on a workspace
- **Reported:** 2026-12-17

## Symptom

A name may be one of several by two ways of reading it. The engine says the one way, the reference evaluator the other:

- the engine: "what `lc4()` calls is not known: `getenv.getenv` is imported as `common.own.getenv` and `os.getenv` and
  `os.getenv.getenv`"
- the evaluator: the same with `getenv.environ`, `common.own.environ`, `os.environ` and `os.getenv.environ`

## Reproduction

```bash
python3.12 native/conformance/record/py/random_rules.py python3.12 --projects 101 --seed 709203967 --only-names
```

Project 100 differs in four rules. It does so on d127ad2f too, before the trial's fixes.

## Root cause

Not looked into. Which of the open ways of a name is said first is chosen in `native/crates/eess-py-native/src/names.rs` and in
`native/conformance/record/py/rules.py`, each by its own order.

## Fix

Say the same one in both: the first by its text, as other lists of these words are sorted. The way names are followed is being
designed again (tasks 93 and 95), so it belongs with what comes of that.

## Verification

- [ ] The project above differs in nothing
