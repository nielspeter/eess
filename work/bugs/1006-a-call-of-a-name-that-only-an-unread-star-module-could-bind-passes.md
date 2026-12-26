# Bug 1006: a call of a name that only an unread `*` module could bind passes

## Status

- **State:** Draft. Reproduced on two engines by the review of pull request #454, not designed.
- **Severity:** High: a false pass on source as written. A forbidden call is not found, and nothing says that the rule could not judge it.
- **Origin:** self-found · the review of pull request #454 (the boundary of [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)), its S6. It is older than that change: the engine before it answers the same.
- **Reported:** 2026-12-26
- **Scope:** eess-py: `not_call`, `not_read` and what else asks what a name is, where the rule selects the calling file and not the module that a `*` import names.

## Symptom

```python
# m.py: not UTF-8 (`# caf\xe9`), or one that does not parse (`def (:`)
# a.py
from m import *

getenv("X")
```

`calls(p).that().reside_in("a.py").should().not_call("os.getenv")` passes, with no finding and no cause. The same where `a.py` is
`from ghost_xyz import *` and no such package is installed.

| `m.py`                                                     | the rule selects | answer                                        |
| ---------------------------------------------------------- | ---------------- | --------------------------------------------- |
| `from os import getenv` (read)                             | `a.py`           | the finding                                   |
| `from os import getenv` and `__all__ = [n for n in dir()]` | `a.py`           | a cause: "a `*` import may bind `getenv`"     |
| not UTF-8                                                  | `a.py`           | **passes**                                    |
| does not parse                                             | `a.py`           | **passes**                                    |
| not installed (`from ghost_xyz import *`)                  | `a.py`           | **passes**                                    |
| not UTF-8, or does not parse                               | every file       | a cause: the unread file itself, as a subject |

## Root cause

Not looked for. A `*` import of a module whose `__all__` is put together says that it may bind the name; a `*` import of a module
that is not read, does not parse or is not found says nothing, though it may bind any name. The cause that such a file is as a
subject is said only where the rule selects it. [Bug 1001](./1001-a-name-an-import-binds-is-certain-under-a-later-star-of-a-module-nobody-finds.md)
is a neighbour (a name an import binds, under a later `*` of a module nobody finds).

## Verification

- [ ] Red first, through `.check()`: the three rows that pass, each a cause.
- [ ] Still the finding where `m.py` is read, and no cause for a name that `a.py` binds itself after the `*`.
- [ ] The count over the 314 projects of the corpus, before and after.
