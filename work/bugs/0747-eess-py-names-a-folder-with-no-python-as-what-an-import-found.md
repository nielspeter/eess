# Bug 0747: eess-py names a folder with no Python as what an import found

## Status

- **State:** Draft
- **Severity:** Low — the finding is made, at the right line, and is right. The path in its words is of a
  folder that holds no Python.
- **Origin:** self-found · the random projects of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 38 and 39, seed 171226
- **Reported:** 2026-12-17

## Symptom

`app` is a folder without an `__init__` in two roots: `proj/libs/app` holds modules, and `proj/app` a
`settings.yaml` alone. `import app` breaks an `onlyImport` rule, and eess-py says
`` `import app` imports `app` (`proj/app`) ``. The reference evaluator says `proj/libs/app`, the folder a
reader has to look at, and the first that Python finds in the order the roots are given.

## Reproduction

```bash
python3.12 native/conformance/record/py/random_rules.py python3.12 --projects 1600 --seed 171226 --number 1155
```

## Root cause

Not looked for. The words take the first place of the namespace package (`shown` of a module in
`native/crates/eess-py-native/src/imports.rs`), and the engine's order of those places is not the path's here.

## Fix

Not designed.

## Verification

- [ ] Red test written first
