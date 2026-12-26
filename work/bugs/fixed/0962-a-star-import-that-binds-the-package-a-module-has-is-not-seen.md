# Bug 0962: a `*` import that binds `__package__` is not seen

## Status

- **State:** Fixed — 2026-12-26, for the list as it is written. An `__all__` that is put together as the module runs stays outside by [ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s amendment of 2026-12-25, as this record said when it was left open.
- **Severity:** High by the board's scale, for it is a false green. Not met: no `__all__` in the 102,701 Python files of the 314 projects of the reviews holds the name.
- **Origin:** self-found · the review of the first rule of [bug 0933](./0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md)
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

## Fix

A module sets its own package by its own statements, or by a `*` import of a module of the project whose `__all__`, as it is written, lists `__package__` (`Modules::sets_own_package`, `native/crates/eess-py-native/src/bindings.rs`; `sets_own_package` in `native/conformance/record/py/rules.py`). The three readers that asked the first now ask both: what a relative import names, what a package binds by one, and what a `*` import of a package takes. What they say is what they said of a module that writes `__package__` itself: "this module sets its own `__package__`, from which Python reads its relative imports".

One limit is kept and stated (`docs/python.md`, "What eess-py judges"): a `*` import of a module that is found and not read is not taken to give `__package__`, though an `__all__` that nobody could read may list it. A doubt there would make every relative import after a `*` of an unread module "not known"; no file of the corpus has the shape, and the unread file is reported itself (decided by the coordinator, 2026-12-26, on the review of pull request #466; pinned by the recorded rule `calls`, "a relative import after a `*` import of a module that does not parse"). A relative import written before the `*` is doubted too, which is [bug 1010](../1010-a-relative-import-before-the-star-that-takes-a-package-is-not-known.md).

## Verification

- [x] A recorded case, red first: `cycles`, "a relative import of a module that takes its **package** by a `*` import", and the two beside it for what a package binds and what a `*` of it takes; `packages/py/tests/test_unread.py` through `.check()`, red on the base's wheel, for a list, a tuple and a name written in two pieces (`"__pack" "age__"`, which is one string as written).
- [x] An `__all__` that is put together as the module runs — dropped on purpose: outside by the amendment, as the State line says. Its count over the corpus is not taken.
- [x] The count over the 314 projects: no `__all__` of the 102,701 files lists the name (20 files hold both words, none in a list), so no answer moves.
