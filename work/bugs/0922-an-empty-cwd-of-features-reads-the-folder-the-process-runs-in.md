# Bug 0922: an empty `cwd` of `features()` reads the folder the process runs in

## Status

- **State:** Draft
- **Severity:** Low — it takes an empty text for `cwd`, as a variable that is not set gives, and then a rule is judged on
  the feature files of another folder than its author means
- **Origin:** self-found · [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 82, eess-gherkin's
  rules in Python
- **Reported:** 2026-12-23

## Symptom

`features({ roots, cwd: '' })` loads the `.feature` files under the folder the process runs in. Before the native engine (eess 8595143) it threw what Node throws of the folder: `ENOENT: no such file or directory, scandir ''`. A `cwd` that names a folder that
is not there is refused by both. So is an empty `cwd` of eess-md's `corpus()`.

## Reproduction

```ts
import { features } from '@nielspeter/eess-gherkin'

features({ roots: ['**'], cwd: '' }).scenarios().length // those of the working folder; 8595143 throws
```

From Python the same: `features(roots=["**"], cwd="")`.

## Root cause

`features()` (`native/crates/eess-gherkin-native/src/load.rs`) joins `cwd` to the folder the request runs in, and an empty text joined
is that folder. `readdirSync('')`, which it stands for, names no folder.

## Fix

Not built. An empty `cwd` stops the load with the error of a folder that is not there. Python hands the text to the engine as it is
given, so it refuses it from then on; its own test (`packages/gherkin/python/tests/test_gherkin.py`) reads the empty text as the
working folder until then.

## Verification

- [ ] The reproduction throws `ENOENT: no such file or directory, scandir ''`; red before the fix.
- [ ] An absent `cwd` still reads the working folder.
