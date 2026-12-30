---
'@nielspeter/eess-binding': minor
'eess-py': minor
---

**A check that was green can turn red: `have_type_hints()` over a class whose base may be one of two classes, where one is an enumeration and the other is not.** The members of an enumeration are asked no hint. eess-py took the class for one where either of the two was, so a plain class's fields passed without their hints:

```python
if sys.platform == "win32":
    class Kind(enum.Enum): ...
else:
    class Kind: ...


class Order(Kind):
    size = 1  # asked for its hint now
```

**Who is affected:** a project that defines a class twice under one name, once as an enumeration, and has another class extend it. Of 185 open-source applications none has it: their 209,251 findings are the same.

**What to do:** give the field its hint, or give the two classes two names. An import beside a class of the same name is read as before: the import is what the name is, but where a `try` says that it may fail.
