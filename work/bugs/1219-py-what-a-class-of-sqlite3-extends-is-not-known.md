# Bug 1219: py: what a class of `sqlite3` extends is not known, though the interpreter says it

## Status

- **State:** Draft. Met in Django's own source; confirmed by a run on Python 3.13.
- **Severity:** Low: a finding that says the truth and that its reader cannot mend, never a pass. In the 185 applications of the corpus, 2 files have a class under one of `sqlite3`'s, both of them tests.
- **Origin:** met · 2026-12-31, the wide comparison of [plan 1235](../plans/completed/1235-eess-py-a-class-is-a-subject-of-its-own.md), tasks 5 to 7
- **Reported:** 2026-12-31

## Symptom

```python
import sqlite3


class Wrapped(sqlite3.Cursor): ...
```

`classes(p).that().extend("Exception").should().not_exist()` fails with

> whether a class extends `Exception` is not known: what `sqlite3.Cursor` extends is not read: no folder holds `sqlite3.Cursor`, and whether `sqlite3` binds `Cursor` is not read

`Cursor` extends `object`, and the interpreter says so of `_sqlite3.Cursor`, which it is. There is nothing to install and no file to correct. The one way out is to leave the class out of the rule. `socket.timeout`, `struct.error`, `curses.error` and `ssl.SSLError` are found under `Exception`, as they should be.

## Root cause

Not looked for yet, and to be shown before it is mended. `sqlite3/dbapi2.py` takes all of the compiled `_sqlite3` by a `*`, and has a `__getattr__` of its own for one old name (`version_info`). A module with a `__getattr__` may give any name, so what the `*` gives is not taken as certain.
