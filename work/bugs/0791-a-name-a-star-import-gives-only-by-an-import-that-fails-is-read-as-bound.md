# Bug 0791: a name a star import gives only by an import that fails is read as bound

## Status

- **State:** Draft
- **Severity:** Low. The random step of CI goes red on it: once in 107 runs of the branch that fixed
  [bug 0762](./fixed/0762-the-random-projects-of-names-make-one-python-cannot-run.md). The reference evaluator reads an import that Python
  cannot run as one that takes what a package binds; whether the engine reads it alike, and which verdict that changes, is not looked into.
- **Origin:** self-found · the proof of [bug 0762](./fixed/0762-the-random-projects-of-names-make-one-python-cannot-run.md)'s branch, the
  random step of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md) run 107 times: seed 360709215, project 65
- **Reported:** 2026-12-18

## Symptom

Under every order of the roots, Python's run of the import (`ran_as_found` in `native/conformance/record/py/rules.py`) says:
`proj/tests/a/yaml/db.py:3` `from . import util`: "Python raises ImportError, and it is read as" the package `yaml` alone, no
submodule and nothing that is not known.

- `proj/tests/a/yaml/__init__.py`: `from lib import *`
- `proj/lib/__init__.py`: `extend_path` on its `__path__`, then `try: from gone import util` / `except ImportError: pass`; no `__all__`
- `yaml` holds no module `util` (a `util.pyi` alone), and no root holds `gone`.

So `yaml` binds `util` only where `lib`'s import of `gone` runs, which it never does here, and Python raises.

## Reproduction

```bash
python3.12 -I native/conformance/record/py/random_rules.py python3.12 --seed 360709215 --number 65 --keep <folder>
```

Six seconds. The code of [bug 0765](./fixed/0765-eess-py-takes-a-module-whose-own-import-fails-for-one-a-star-import-takes.md)'s fix
does not touch it: that changed what a `*` import depends on in a cycle, and this is what `from . import util` names.

## Root cause

Not looked into. A name the `*` gives is asked of `lib` (`bound` in the evaluator, `Modules::binds` in
`native/crates/eess-py-native/src/bindings.rs`), and an import under `try` that binds it is read as binding it, where the import is of a
module that may be missing.

## Fix

Not designed.

## Verification

- [ ] Red test written first
- [ ] The project above differs in nothing
