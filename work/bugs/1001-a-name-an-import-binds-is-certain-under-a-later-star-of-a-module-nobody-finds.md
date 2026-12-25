# Bug 1001: a name an import binds is certain under a later star of a module nobody finds

## Status

- **State:** Draft
- **Severity:** Low: a wrong verdict in a narrow shape. The star has to stand after the import, the module it is of has to be the project's own and missing, and it has to give the same name.
- **Origin:** self-found, in the review of [bug 0969](./fixed/0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md)
- **Reported:** 2026-12-24

## Symptom

```python
# app/uses.py, in a project with no app/gone.py
from functools import partial as mark
from .gone import *


@mark
def f(x: int) -> None: ...


mark(len)
```

Python binds `mark` again at the second line where `app.gone` has one.

| rule                                                    | said                                                                        |
| ------------------------------------------------------- | --------------------------------------------------------------------------- |
| `have_decorator("functools.cache")` … `.expect_empty()` | **green**, none examined                                                    |
| `call("functools.cache")` … `.expect_empty()`           | **green**, none examined                                                    |
| `not_call("functools.cache")`                           | **green**, two examined                                                     |
| `not_read("functools.cache")`                           | red for `int` and `len` ("it may come from `app.gone`"), and not for `mark` |

So in one file a builtin is said to be not known because of the star, and the name that the star would replace is not.

## Root cause

For a name that an import binds in the same file, the names that a `*` import may give are kept beside it (`starred.given()`, `native/crates/eess-py-native/src/names/ways.rs`), and why the star's module is not known is
not (`starred.gaps`, which holds what [bug 0969](./fixed/0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md) added). The reference evaluator (`native/conformance/record/py/names.py`) does the same, so no comparison is red.

## What a fix has to settle

Where the star comes first, the later import decides, and the name stays certain. The order of the two is not read today, so a fix that adds the gap without it says a cause there too. Django's `from .local_settings import *` at the end of
a settings file is the common shape, and there it is values that are bound, not callables.
