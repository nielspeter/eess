# Bug 0841: a plain module's name not known passes where one not bound is red

## Status

- **State:** Draft
- **Severity:** High — a false green. Of a module that is no package, a name whose binding is not known passes `onlyImport` unless
  another file bears the name, where the same name not bound is a cause: the verdict turns on the binding, and [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) makes a reading
  the verdict depends on a cause.
- **Origin:** self-found · the re-check of the later commits of pull request #395 (the branch of
  [bug 0791](./fixed/0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)), 2026-12-19
- **Reported:** 2026-12-19

## Symptom

Two plain modules of a root `known/src`, each imported as `from <module> import util` by `known/src/takes_<module>.py`, under
`onlyImport(files("src/<module>.py"))`:

```python
# h_mod.py: the module is not found, so the binding is No
try:
    from . import util
except ImportError:
    pass
```

```python
# j_mod.py: the module is declined (widened calls extend_path), so the binding is Unknown
try:
    from widened.nothere import util
except ImportError:
    pass
```

Python raises `ImportError` on both imports. `h_mod` is a cause on both sides ("binds no `util`"); `j_mod` is green on both. The same
filter passes a plain module whose binding is `Unknown` for an unread `*` import or a `__getattr__` that lists nothing. Before [bug 0791](./fixed/0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)'s
reading of a declined import, `j_mod` was `Yes`, green too.

## Reproduction

The fixture above, in a set in the form of `native/conformance/cases/py-rules/cycles` (with `widened/__init__.py` calling
`extend_path`); the engine's answer by the seam's `judge` example, the evaluator's by `rules.judge`.

## Root cause

Not looked into beyond where it is. For a module that is no package, `Modules::named_things` (`native/crates/eess-py-native/src/modules.rs`,
the arm "A module that is no package holds no other") turns `Binds::Unknown` into a thing only where a rival file bears the name
(`rivalled`); else it names nothing more, and the import passes. The evaluator reads it alike (`held == UNKNOWN and rivals`).

## Fix

Not designed. Where the binding is not known and a verdict turns on it, a cause, on both sides. Part of the fix is the random
generator: it makes no plain module whose only binding of a name is an import that may raise, so CI cannot see this. It must make the
shape.

## Verification

- [ ] Red test written first, by Python
- [ ] The random generator makes the shape above
