# Bug 1233: py: a base that stands in a class's body is read as the module's class of the same name

## Status

- **State:** Draft
- **Severity:** Medium — a false green, in a rare form: two classes of one name, one at the module's top and one in a class's body.
- **Origin:** met · 2026-12-30, the review of [proposal 045](../proposals/045-py-a-class-is-a-subject-of-its-own.md), on eess-py 1.1.2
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

## Root cause

`is_enumeration` asks `names/` for the base (`native/crates/eess-py-native/src/variables.rs:95`), and a local of a class's body is taken for the module's. A kin of
[bug 0880](./0880-an-import-in-a-class-s-body-is-read-as-the-module-s-own.md), read by the reviewer and not traced further.

## Fix

Not built. It is task 2 of [plan 1235](../plans/1235-eess-py-a-class-is-a-subject-of-its-own.md): the base is looked up in the scope it stands in.

## Verification

- [ ] Red test written first: the module above, and the same with the inner class under another name.

Deferred: none
