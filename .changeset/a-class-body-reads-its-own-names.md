---
'@nielspeter/eess-binding': minor
'eess-py': minor
---

**Findings can go quiet, where a class's body gives a name of its own that the module has too** (bug 1233). Both kinds were wrong:

- **A call, a read or a decorator is no longer taken for the module's import.** With `from subprocess import run` at the top, and a `def run` in a class whose body then writes `run()` or `@run`, `not_call("subprocess.run")`, `not_read("subprocess.run")` and `have_decorator("subprocess.run")` reported it. Python calls the class's own.
- **`have_type_hints()` asks no hint of an enumeration's members** where the enumeration's base is defined in a class's body or in a function. It asked for one, which a type checker refuses.

**A check that was green can turn red**, for the same reason. The field `BLUE` here passed `have_type_hints()`, for the base was read as the module's enumeration:

```python
class Colour(enum.Enum):
    RED = 1


class Other:
    class Colour:
        pass

    class Of(Colour):  # the plain class above
        BLUE = 2
```

So can a rule on a class that another class's body defines. `not_read("app.c.Outer.Inner")`, `not_call("app.c.Outer.Inner")` and `have_decorator("app.c.Outer.helper")` now find where `Outer`'s own body reads `Inner` or `Inner.limit`, calls `Inner()` or writes `@helper`. They found it only where `Outer.Inner` was written out. A rule on `app.c.Outer` itself does not: that body never names `Outer`.

**Who is affected:** a project with a class whose body defines, assigns or imports a name that the module has too, and reads it further down in that body. Methods read the module's name, as before.

**What to do:** nothing for the findings that are gone. An `.excluding()` that you wrote for one of them is named as unused, and can go. Where one is gone that you did not expect, look for a statement in the class's body, above the line, that gives the name.

The reason: a class's body reads its own name once it has bound it, and the module's only until then. eess-py always read the module's. Where the class binds the name only under a condition, or may unbind it again (`del run`, `except KeyError as run:`), it may be either from there on. What the module imports by the name is reported as before; of a class or a function that the module defines, a rule that names it (`not_call`, `not_read`, `have_decorator`) now says that it is not known.
