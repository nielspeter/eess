# Bug 0747: eess-py names a folder with no Python as what an import found

## Status

- **State:** Fixed — 2026-12-17, on the branch `eess-py`: of a package spread over several folders, the words show one that the finding is about: one the target names, or for `onlyImport` one that no target does; of those, the first by its path that holds Python.
- **Severity:** Low — the finding is made, at the right line, and is right. The path in its words is of a
  folder that holds no Python.
- **Origin:** self-found · the random projects of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 38 and 39, seed 171226
- **Reported:** 2026-12-17 · **Fixed:** 2026-12-17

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

The words took the first place of the namespace package (`shown` of a module in
`native/crates/eess-py-native/src/imports.rs`), under the first order of the roots that was tried. The package is the same
under each order, and the engine and the evaluator try the orders one after another differently, so either folder could be shown.

## Fix

The folder shown is one that the finding is about: for `notImport` one that a target names, for `onlyImport` one that none
does. Of those, the first by its path that holds Python, whichever root comes first; one with none only where none has any. A file
that stands behind another (a link, a stub beside a compiled module) is shown the same way, by the path the target names. The evaluator does the same.
The first fix chose by path alone, and its words could contradict the finding (`a/plugins` shown, "which the rule forbids:
files 'b/plugins/\*\*'"): its review found that, and the choice by what the rule speaks of is from there. Recorded answers of the sets `imports` and
`identity` name the other path now; their findings, lines and verdicts are as they were.

## Verification

- [x] Red test written first: `a package over two folders, the first of which holds no Python` in the set `identity`, and its
      hand-written verdict; `a package over two folders of Python, whichever root comes first` beside it, and one that is forbidden and one that is allowed over two folders of Python.
- [x] The random project above differs in nothing.

Deferred: none
