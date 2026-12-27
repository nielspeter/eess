# Bug 0881: a branch that raises is read as a way that does not bind

## Status

- **State:** Draft
- **Severity:** Medium. Measured: a false red that cannot be suppressed, on ordinary code.
- **Origin:** self-found · the enforcement review of pull request #405 (its S6), 2026-12-22, older than [bug 0851](./fixed/0851-a-name-a-module-imports-from-itself-as-it-runs-is-read-as-bound.md)
- **Reported:** 2026-12-22

## Symptom

```python
# pkg/util.py
try:
    import json as X
except ImportError:
    raise RuntimeError("pkg needs json")
```

Whoever does `from pkg.util import X` gets "whether `pkg.util` binds `X` is not read". Where the handler runs, the module does not load, so
wherever it loads `X` is bound. The same for `if … elif … else: raise …`.

## Root cause

[Bug 0840](./fixed/0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)'s reading asks that every branch binds the name (`Ways::on_every_way`), and a branch that ends by raising binds nothing.

## Fix

Not designed. A body that always ends in a `raise` leaves by no way that goes on, so it takes nothing from what the others bind. Decide by
Python what else always leaves: `sys.exit()` is a call, and calls are not read so. It moves a reading toward bound, so each form needs
Python's proof, and what goes on after a `try` whose handler raises has to be asked with its `finally`.

## Verification

- [ ] Red test written first, by Python: both forms above, as cases
- [ ] The random generator makes both
- [ ] Measured on the installed packages the review read: how many findings go
