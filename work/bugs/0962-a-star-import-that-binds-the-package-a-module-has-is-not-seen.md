# Bug 0962: a `*` import that binds `__package__` is not seen

## Status

- **State:** Draft. Not closed by [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s amendment of 2026-12-25, though the review that led to it listed this record: `__all__ = ["__package__"]` and the `*` import that takes it are statements of the source, which is what eess-py judges, and nothing here runs to change them. The two forms below that put the list together as the module runs are outside by that amendment; the plain list is what is left.
- **Severity:** High by the board's scale, for it is a false green. Not met: no `__all__` in the 102,701 Python files of the 314 projects of the reviews holds the name.
- **Origin:** self-found · the review of the first rule of [bug 0933](./fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md)
- **Reported:** 2026-12-23

## Symptom

```python
# src/other/listed.py
__all__ = ["__package__"]

# src/app/star_listed.py
from other.listed import *
from .util import WHO
```

Python, on 3.12 to 3.15, binds `__package__` in `app.star_listed` to `"other"`, and `from .util import WHO` takes `other/util.py`. eess-py reads the import from `app` and says nothing.
The same where `__all__` is worked out as the module runs (`[n for n in dir() if n.startswith("__pa")]`), or holds the name in two pieces (`"__pack" "age__"`). A `*` import of a
module without an `__all__` binds no name that starts with an underscore, and is read rightly.

## Root cause

`writes_own_package` (`native/crates/eess-py-native/src/bindings.rs`) asks for a symbol of the module's own scope. What a `*` import binds is no symbol there, and the module that the
`*` names is not asked for its `__all__`.

## What would close it

Before a relative import is read, each `*` import of the module: the `__all__` of what it names, as eess-py reads it already for the names a `*` binds. Where it holds the name, the
module sets its own package; where it is not known what it holds, it may. The second half needs a count first: every module beside a `*` import of a module that eess-py does not find
would be in doubt.

## Verification

- [ ] A recorded case for each of the three, red first
- [ ] The count over the 314 projects, for an `__all__` that is not known
