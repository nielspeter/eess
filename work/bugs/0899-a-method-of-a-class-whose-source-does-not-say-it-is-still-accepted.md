# Bug 0899: a method of a class whose source does not say it is still accepted

## Status

- **State:** Draft
- **Severity:** Medium. A false green, what [bug 0898](./fixed/0898-a-rule-that-names-a-method-of-a-class-passes-over-every-object.md)'s fix
  leaves: 2,764 of the 12,008 public methods that the public classes of the
  standard library have, inherited ones included (Python 3.12.15). Of 551 names that 284 public projects forbid, none is of this kind.
- **Origin:** self-found · the fix of [bug 0898](./fixed/0898-a-rule-that-names-a-method-of-a-class-passes-over-every-object.md)
- **Reported:** 2026-12-23
- **Scope:** eess-py: `not_call`, `not_read`, `have_decorator`, `call`

## Symptom

```python
# app/run.py
import sqlite3

cursor = sqlite3.connect("a.db").cursor()
cursor.execute("delete from t")
```

`calls(p).should().not_call("sqlite3.Cursor.execute").check()` passes, and says nothing of the name. The ten names of this kind that
people are most likely to write, by my judgement, each asked on 2026-12-23:

| name                                                  | why its source does not say it                                                                                     |
| ----------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| `sqlite3.Cursor.execute`, `sqlite3.Connection.commit` | compiled                                                                                                           |
| `datetime.datetime.strftime`                          | compiled, and `datetime.py` takes it from there                                                                    |
| `dict.get`, `str.format`                              | builtins, compiled                                                                                                 |
| `re.Pattern.match`                                    | an assignment: `Pattern = type(_compiler.compile('', 0))`                                                          |
| `socket.socket.send`                                  | its base `_socket.socket` is compiled                                                                              |
| `numpy.ndarray.tostring`                              | compiled                                                                                                           |
| `sqlalchemy.orm.Query.get`                            | a decorator that nobody knows: `@util.became_legacy_20(…)`                                                         |
| `unittest.TestCase.assertEquals`                      | gone from Python 3.12, and the class is handed to a function (`strclass(self.__class__)`), which may give it names |

## Root cause

`classes.rs` reads the source of a class, and of each above it. Of the 2,764 methods of the standard library that it leaves unsaid:

| methods | why                                                                                                                                                                             |
| ------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 2,395   | the class that defines it has no source in Python: it is compiled, or made by a call                                                                                            |
| 191     | the source defines it, and is not reached: below a base that is not read (`encodings.cp949.StreamWriter`), or in a class that an assignment names (`asyncio.SelectorEventLoop`) |
| 91      | the body gives it by an assignment (`do_n = do_next` in `pdb.Pdb`)                                                                                                              |
| 55      | it is not in the class's body: something gives it to the class                                                                                                                  |
| 23      | a decorator that nobody knows                                                                                                                                                   |
| 9       | an assigned call, or two of these                                                                                                                                               |

## Fix

Not built. Two sources would say it, neither of which needs the class of an object:

1. **The interpreter, for the standard library.** eess-py's Python side already imports the standard library's modules that a rule names,
   to send what each holds (`named_stdlib_modules`, [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)). It can
   send, for each name of a rule that lies under a class there, what `inspect.getattr_static` gives: a function or a method descriptor is an
   object's, a `classmethod` or `staticmethod` is not. That settles every name of the standard library, compiled or not.
2. **The stub beside a compiled module** (`numpy/__init__.pyi`), for an installed package, which eess-py does not import. A stub is Python's
   syntax, and the same reading holds for it.

## Verification

- [ ] The ten names above, each a finding, and `datetime.datetime.now` and `dict.fromkeys` none.
- [ ] Held against the interpreter over the standard library, as [bug 0898](./fixed/0898-a-rule-that-names-a-method-of-a-class-passes-over-every-object.md)'s fix was: none called through the class is refused.
