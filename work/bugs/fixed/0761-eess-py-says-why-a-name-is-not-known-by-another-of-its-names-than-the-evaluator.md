# Bug 0761: eess-py says why a name is not known by another of its names than the evaluator

## Status

- **State:** Fixed — 2026-12-17, on the branch `eess-py`: of two reasons, both sides say the first by its words.
- **Severity:** Low — words alone: both make the same call a cause. But the random comparison that CI runs is red on such a
  project, about one in 1,600.
- **Origin:** self-found · the random projects of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), seed 709203967, beside the fixes of the trial on a workspace
- **Reported:** 2026-12-17 · **Fixed:** 2026-12-17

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

A name may be open for more than one reason: `two` is given both by a `*` import and by an assignment in a function, and each leads to another name that is
imported twice. Both sides kept the first reason they met, the engine (`Candidates` and `Held` in
`native/crates/eess-py-native/src/names.rs`) and the evaluator (`join` and `names_of_read` in `native/conformance/record/py/rules.py`), each in the
order in which it happens to ask.

## Fix

Each keeps the smaller by its text (`first_said`), as the reasons for a name that may be another already were. Found and tried by the enforcement review of
the trial's group.

## Verification

- [x] Red test written first: the rule "a name that is open for two reasons" of the set `calls`, made of the random project's shape
- [x] The project above differs in nothing
