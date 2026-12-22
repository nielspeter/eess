# Bug 0880: an import in a class's body is read as the module's own

## Status

- **State:** Draft
- **Severity:** Medium. Measured: a false green. An import of the name passes `onlyImport` where Python raises `ImportError`.
- **Origin:** self-found · the enforcement review of pull request #405 (its S3), 2026-12-22, older than [bug 0851](./fixed/0851-a-name-a-module-imports-from-itself-as-it-runs-is-read-as-bound.md)
- **Reported:** 2026-12-22

## Symptom

```python
# pkg/util.py
class K:
    from os import path as X

# taker.py
from pkg.util import X
```

Python 3.12 to 3.15: `X` is a name of the class `K`, and `taker` raises `ImportError`. `onlyImport` of `pkg/util.py` over `taker.py` is
green, on the engine and the evaluator. `from .util import X` inside such a class is green as well. Of 1,500 random modules that import a
name from themselves, it made all of the 5 false greens left.

## Root cause

`by_its_imports` and `binds_by_statement` in `native/crates/eess-py-native/src/bindings.rs`, and the evaluator's `bound` and
`on_some_ways`, leave out an import in a function (`context.function`) and not one in a class. The fact that settles it is there:
`imported` lists the imports that give the module a name, a class's left out.

## Fix

Not designed. Read the module's imports by `facts.imported`, on both sides.

## Verification

- [ ] Red test written first, by Python: both forms above, as cases
- [ ] The random generator makes an import of a name in a class's body, and a module that imports it
