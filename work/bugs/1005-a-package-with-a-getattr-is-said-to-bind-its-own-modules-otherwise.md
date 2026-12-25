# Bug 1005: a package with a `__getattr__` is said to bind its own modules otherwise

## Status

- **State:** Draft. Split from [bug 0992](./fixed/0992-a-package-that-touches-builtins-is-said-to-bind-its-own-modules-otherwise.md) when the rest of it was closed. Measured there, not designed.
- **Severity:** Medium: a cause where the answer is known, never a pass. The count is in "Measured".
- **Origin:** self-found · thirty causes drawn by lot while building [bug 0979](./fixed/0979-a-circular-import-by-a-read-of-a-package-passes.md)
- **Reported:** 2026-12-25
- **Scope:** eess-py: `be_free_of_cycles()`, of a `from` import of a module of a package whose `__init__` defines `__getattr__`, and of a read of it through an import.

## Symptom

```python
# app/__init__.py
import importlib


def __getattr__(name):
    return importlib.import_module(f"{__name__}.{name}")
# app/orders.py
from app import money
# app/money.py
import app.orders
```

"what `from app import money` imports is not known: `app` may bind that name to something else than its module `app.money`". Without the `__getattr__` it is the finding that it should be: "`from app import
money` is in an import cycle". Python 3.12 to 3.15 give `app.orders` the module `app.money`: a module's `__getattr__` is asked only for a name the module does not have, and Python gives a package the
name of each module of it that is loaded.

## Root cause

A module-level `__getattr__` (PEP 562) is read as it was before [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s amendment of 2026-12-25: what it returns is not read, so a
name the package does not bind is one it may serve. That is the source as written, and the amendment keeps it. What is not asked is whether the name is a module of the package that the import itself loads,
which Python binds before any `__getattr__` is asked.

## Measured

[Bug 0992](./fixed/0992-a-package-that-touches-builtins-is-said-to-bind-its-own-modules-otherwise.md) drew thirty causes by lot: ten were of one project's `__getattr__` that loads the module and sets it by
`globals()`, and in none of the ten can the name be anything but the module. Over the 314 projects of the corpus, after the amendment, 531 causes over the seven rules of that measurement still say "may bind that name to something else" (3,653 before it), in 20 projects; a `__getattr__` and a `*` import of what is not read are the grounds left, and they were not counted apart.

## Verification

- [ ] Red first, through `.check()`: the three files above are found to be on the cycle, and not "not known".
- [ ] A cause still: a package whose `__getattr__` is there and that holds no module of the name.
- [ ] The count over the corpus, before and after.
