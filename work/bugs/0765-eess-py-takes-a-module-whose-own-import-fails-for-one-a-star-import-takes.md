# Bug 0765: eess-py takes a module whose own import fails for one that a star import takes

## Status

- **State:** Draft
- **Severity:** Low — a finding said for certain of a module that Python does not give the importer. It takes a package that
  imports its own module under `try`, with a fallback, and a module that cannot load. The finding can be waived.
- **Origin:** self-found · the random projects of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 93,
  seed 93001, project 339, on the code from before that task; and seeds 180102, project 240, and 240101, project 261, after it
- **Reported:** 2026-12-17

## Symptom

`app/pkg/__init__.py`:

```python
try:
    from . import db
except ImportError:
    db = None
```

`app/pkg/db.py` says `import not_installed`, and `app/user.py` says `from .pkg import *`. In Python `app.user.db` is `None`, and
`app.pkg.db` is not among the loaded modules. `notImport(files("app/pkg/db.py"))`, asked of `app/user.py`, is a finding for
certain, where a cause is right: the `*` may take the module or what the package binds in its place.

## Reproduction

```bash
python3.12 native/conformance/record/py/random_rules.py python3.12 --projects 400 --rules 6 --seed 93001 --number 339
```

## Root cause

What a `*` import takes of a package with no `__all__` is every module of it that its `__init__` imports
(`imported_of_its_own` in `native/crates/eess-py-native/src/bindings.rs`). Whether the `__init__` binds the name to something else
too is asked of `from pkg import db` (`Takes::Either`), and not of the `*`. The reference evaluator reads it alike
(`starred` in `native/conformance/record/py/rules.py`).

## Fix

Not designed. A name that the `__init__` binds besides is one or the other there too.

## Verification

- [ ] Red test written first
- [ ] The random project above differs in nothing
