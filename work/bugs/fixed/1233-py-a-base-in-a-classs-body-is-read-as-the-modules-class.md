# Bug 1233: py: a base that stands in a class's body is read as the module's class of the same name

## Status

- **State:** Fixed — a name in a class's body is the class's from where a statement directly in the body has bound it, and until then what is around the class
- **Severity:** Medium — a false green, in a rare form: two classes of one name, one at the module's top and one in a class's body.
- **Origin:** met · 2026-12-30, the review of [proposal 045](../../proposals/045-py-a-class-is-a-subject-of-its-own.md), on eess-py 1.1.2
- **Reported:** 2026-12-30

## Symptom

```python
class Colour(Enum):
    RED = 1

class Other:
    class Colour:
        pass

    class OfColour(Colour):  # Python takes Other.Colour, which is no enumeration
        C = 1
```

`variables(p).that().are_class_fields().should().have_type_hints()` passes `C`: it takes `OfColour` for an enumeration, whose members need no hint. With the inner class named `Colour2`, and nothing else changed,
the rule reports `Other.OfColour.C`. Run on eess-py 1.1.2 and Python 3.13; `Other.OfColour.__mro__` has `Other.Colour`.

**Wider than reported.** The same run, on eess-py 1.1.3 beside Python 3.13:

- With `from app.kinds import Colour` at the module's top in place of the class, `C` passes in the same way.
- An enumeration of the class's own that the module has no name for, and one that a function defines, is not seen as one: its members are asked for a hint, which a type checker refuses. A finding that is wrong.
- `from subprocess import run`, and a class with a `def run` of its own whose body then calls `run()`: `not_call("subprocess.run")` reports the call. Python calls the class's.

## Root cause

A class's body looks a name up in its own names first, and in the module's while it has not bound it. The scopes (`native/crates/eess-py-native/src/scopes/names.rs`) had the second half without its condition, as
[spike 0693](../../spikes/0693-how-eess-py-proves-what-a-name-resolves-to.md) wrote it down: whatever the module calls by the name was read, whether the class had bound it by then or not. And no fact said which `class` or `def` statement
a class's body or a function gives a name, so `names/` looked among the module's own alone.

## Fix

Task 2 of [plan 1235](../../plans/completed/1235-eess-py-a-class-is-a-subject-of-its-own.md).

- **Two facts of each read of a name**, compared with CPython's on four versions: `in_its_class`, a statement directly in the class's body has bound the name by then, so that nothing around the class is read; and `own_defs`, the definitions
  of that body, or of the function, which the name may be.
- **`names/` reads a class's own name as it reads a function's:** none of the module's, whatever the module calls by it. What the body defines has its name, `module.Outer.Inner`; a rule may ask by it, but for a method, which `not_call` refuses as before (a function whose first parameter is `self`).
- **A definition under a condition** (`if …:` in the class's body) leaves two: the class's and the module's. What the module imports by the name is reported as before; a rule that names what the module defines is told that it is not known.
- **A name that is unbound again** (`del run`, or the end of an `except … as run:`, at any depth in the body) may be either from the first statement on that holds one, and from its start, for a loop comes back to what is above the `del`.
  The review of the first build found this: `def run…; del run; run()` calls the module's `run`, and had gone quiet.

[Bug 0880](../0880-an-import-in-a-class-s-body-is-read-as-the-module-s-own.md) is another path to a kindred fault, what another module takes of this one, and stays open.

**What it leaves open.** Only a statement that stands directly in the class's body binds a name for certain; one within a `with`, a loop or a `try` does not, and there both are read. Two shapes stay as they were in 1.1.3:

- `run()` above a `from other import run` of the same body is passed over, though Python calls the module's there.
- From Python 3.14 on an annotation is read once the body has run, so `x: run` above the class's own `def run` is the class's. `not_read("subprocess.run")` reports it. One below the `def` is read as the class's on every version.

A third was closed by task 3 of the plan: `have_type_hints()` asked no hint where a base may be one of two classes and one is an enumeration (`if …: class Colour: …`, then `class Of(Colour)`).

## Verification

- [x] Red test written first: the module above, and the same with the inner class under another name. Red on 1.1.3; now the module `app/bases.py` of the recorded set `variables`, 16 shapes, where the recording stops if Python's own `issubclass` says
      otherwise of a class.
- [x] The recorded set `calls` had this very fault excused (`wider`, "nothing says whether the class has bound it yet"). The excuse is gone, and Python's run of the set agrees.
- [x] A sabotage row for each branch that decides (`own: …` in `native/crates/eess-py-native/tests/sabotage.py`).

Deferred: none
