# Bug 0791: a name a star import gives only by an import that fails is read as bound

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-flakes`: an import of what no finder finds raises, and binds nothing, as `from . import x` with no `x` already did.
- **Severity:** Low. The random step of CI goes red on it: once in 107 runs of the branch that fixed
  [bug 0762](./0762-the-random-projects-of-names-make-one-python-cannot-run.md). The reference evaluator reads an import that Python
  cannot run as one that takes what a package binds, and the engine alike: `onlyImport` passed an import that raises.
- **Origin:** self-found · the proof of [bug 0762](./0762-the-random-projects-of-names-make-one-python-cannot-run.md)'s branch, the
  random step of [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md) run 107 times: seed 360709215, project 65
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-18

## Symptom

Under every order of the roots, Python's run of the import (`ran_as_found` in `native/conformance/record/py/rules.py`) says:
line 3 of `proj/tests/a/yaml/db.py`, `from . import util`: "Python raises ImportError, and it is read as" the package `yaml` alone, no
submodule and nothing that is not known.

- `proj/tests/a/yaml/__init__.py`: `from lib import *`
- `proj/lib/__init__.py`: `extend_path` on its `__path__`, then `try: from gone import util` / `except ImportError: pass`; no `__all__`
- `yaml` holds no module `util` (a `util.pyi` alone), and no root holds `gone`.

So `yaml` binds `util` only where `lib`'s import of `gone` runs, which it never does here, and Python raises.

## Reproduction

```bash
python3.12 -I native/conformance/record/py/random_rules.py python3.12 --seed 360709215 --number 65 --keep <folder>
```

Six seconds. The code of [bug 0765](./0765-eess-py-takes-a-module-whose-own-import-fails-for-one-a-star-import-takes.md)'s fix
does not touch it: that changed what a `*` import depends on in a cycle, and this is what `from . import util` names.

## Root cause

Whether a module binds a name (`Modules::start` in `native/crates/eess-py-native/src/bindings.rs`, `bound` in the evaluator) read every
import that binds the name as binding it. An import of a module that no finder finds raises `ImportError` instead, and binds nothing:
under `try` the module goes on without the name, and without `try` it does not load. The `*` is not needed: `from gives import util`, where
`gives` binds `util` only by `from gone import util` under `try`, is read alike.

## Fix

The engine's own shape, applied: `start` already read "`from . import x`, where there is no `x`: it raises, and binds nothing" (`broken`).
An import whose module resolves to `Found::NotFound` is read the same way, and the evaluator alike (`answer["found"] == "not-found"`). A
module found that lacks the name (`from os import nothere`) is not this record's: it is read as before. Nothing new is named.

`onlyImport(files("src/gives/__init__.py"))` asked of `from gives import util` was green: the import was read as taking what `gives`
binds. It is a cause now, "`gives` is `…/gives/__init__.py`, which binds no `util` that can be read and holds no module of that name".

## Verification

- [x] Red test written first, by Python: the files now in the set `identity` (`fixture/star/src/gives`, `failing` and their importers),
      recorded alone in a set of their own, stop the evaluator as it was on both imports ("Python raises ImportError, and it is read as" the
      package); the engine said `onlyImport` green. Two rules added to `identity`, each a cause by hand.
- [x] The project above differs in nothing.

Deferred: none
