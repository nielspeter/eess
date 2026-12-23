# Bug 0899: a method of a class whose source does not say it is still accepted

## Status

- **State:** Draft
- **Severity:** Medium. A false green, what [bug 0898](./fixed/0898-a-rule-that-names-a-method-of-a-class-passes-over-every-object.md)'s fix
  leaves: @@REST@@. Of 551 names that 284 public projects forbid, none is of this kind.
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

| name                                                  | why its source does not say it                                                                      |
| ----------------------------------------------------- | --------------------------------------------------------------------------------------------------- |
| `sqlite3.Cursor.execute`, `sqlite3.Connection.commit` | compiled                                                                                            |
| `datetime.datetime.strftime`                          | compiled, and `datetime.py` takes it from there                                                     |
| `dict.get`, `str.format`                              | builtins, compiled                                                                                  |
| `re.Pattern.match`                                    | an assignment: `Pattern = type(_compiler.compile('', 0))`                                           |
| `socket.socket.send`                                  | its base `_socket.socket` is compiled                                                               |
| `numpy.ndarray.tostring`                              | compiled                                                                                            |
| `pydantic.BaseModel.dict`                             | the package gives `BaseModel` by its `__getattr__`                                                  |
| `unittest.TestCase.assertEquals`                      | gone from Python 3.12, and nothing says so: a function of the module sets names on what it is given |

## Root cause

`classes.rs` reads the source of a class, and of each above it. @@WHY@@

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
