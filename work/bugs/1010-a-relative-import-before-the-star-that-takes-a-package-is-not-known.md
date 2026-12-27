# Bug 1010: a relative import written before the `*` that takes a package is "not known"

## Status

- **State:** Draft
- **Severity:** Low: a false red, a cause where Python settles the answer. Not met: no `__all__` of the 102,701 files of the corpus lists `__package__`.
- **Origin:** self-found · the review of pull request #466 (its case K1), on the fix of [bug 0962](./fixed/0962-a-star-import-that-binds-the-package-a-module-has-is-not-seen.md)
- **Reported:** 2026-12-26
- **Scope:** eess-py: every rule that reads a relative import, in a module with a `*` import of a module whose `__all__` lists `__package__`.

## Symptom

```python
# other/listed.py
__all__ = ["__package__"]

# app/s.py
from .util import WHO
from other.listed import *
```

Python reads `from .util import WHO` from `app`, for the `*` has not run yet. eess-py says "what `from .util import WHO` imports is
not known: this module sets its own `__package__`, from which Python reads its relative imports".

## Root cause

`Modules::sets_own_package` (`native/crates/eess-py-native/src/bindings.rs`) answers for the module, not for a line of it, as it did
for a module that writes `__package__` itself: a relative import above the statement that sets the package is doubted there too. Its
three readers (what a relative import names, what a package binds by one, what a `*` import of a package takes) would each have to ask
by the line of the import. Not built with [bug 0962](./fixed/0962-a-star-import-that-binds-the-package-a-module-has-is-not-seen.md): it is a doubt and no false pass, and no file of the corpus has the shape.

## Verification

- [ ] Red first: the case above passes `only_import` of `app/util.py`
- [ ] The same for a module that writes `__package__ = …` below a relative import, whichever way that is decided
