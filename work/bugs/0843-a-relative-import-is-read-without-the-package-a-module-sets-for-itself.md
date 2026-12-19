# Bug 0843: a relative import is read without the package a module sets for itself

## Status

- **State:** Draft
- **Severity:** High — a false green, rare: the pattern is deprecated (Python warns that `__package__` differs from
  `__spec__.parent`), and 3.15 still honours it.
- **Origin:** self-found · the re-check of the later commits of pull request #395 (the branch of
  [bug 0791](./fixed/0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)), 2026-12-19
- **Reported:** 2026-12-19

## Symptom

```python
# g_past_pkg/__init__.py
__package__ = "other_pkg.inner"
from .. import util
```

```python
# other_pkg/__init__.py
util = 1
```

`g_past_pkg/util.py` exists too. Python 3.13 and 3.15 bind `g_past_pkg.util = 1`: the relative import is read from the package the
module sets for itself, `other_pkg.inner`, so `..` is `other_pkg`, and `util.py` is never loaded. The engine reads `from .. import util`
as a relative import past the top that binds nothing, so `from g_past_pkg import util` takes the submodule `util.py`, and so does the
evaluator: `onlyImport(files("src/g_past_pkg/util.py"))` asked of `takes_g_past_pkg.py` is green where Python takes `other_pkg`'s `util`.
Python's own run of the import (`ran_as_found`) reports two imports read otherwise.

## Reproduction

The fixture above, in a set in the form of `native/conformance/cases/py-rules/cycles`, with `takes_g_past_pkg.py` saying
`from g_past_pkg import util`.

## Root cause

Not looked into. Neither side reads an assignment to `__package__`: a relative import is resolved from the module's own name
(`Resolver::resolve_inside`, `native/crates/eess-py-native/src/resolve.rs`), and the evaluator alike.

## Fix

Not designed: read `__package__` where it is set by a literal, or say the import is not known where it is set otherwise. Part of the
fix is the random generator: it makes no module that sets `__package__`, so CI cannot see this. It must make the shape.

## Verification

- [ ] Red test written first, by Python
- [ ] The random generator makes the shape above
