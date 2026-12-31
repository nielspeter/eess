# Bug 1215: an `Enum` that a module imports and defines too is an enumeration in its own file, and none in another

## Status

- **State:** Draft. Confirmed by a run of the release 1.1.3 and of the engine of task 3 of [plan 1235](../plans/completed/1235-eess-py-a-class-is-a-subject-of-its-own.md): they answer alike.
- **Severity:** Low. No false pass. A wrong red whose advice a type checker refuses: 23 findings in 2 of 185 open-source applications.
- **Origin:** the count of [bug 1214](./fixed/1214-py-the-members-of-another-packages-enumeration-are-asked-for-hints.md), 2026-12-30
- **Reported:** 2026-12-30

## Symptom

```python
# app/enums.py
if TYPE_CHECKING:
    from enum import Enum
else:

    class Enum(metaclass=EnumMeta): ...


class Here(Enum):
    ONE = 1
```

```python
# app/there.py
from app.enums import Enum


class There(Enum):
    ONE = 1
```

`variables(p).should().have_type_hints()` passes `Here.ONE`, and says "`There.ONE` has no type hint". The base is one and the same. So it is for `class After(app.plain.Enum)`, where `app/plain.py` imports `Enum` and then defines a class of that
name, under no condition.

## Root cause

`native/crates/eess-py-native/src/names/ways.rs` reads a module's name in two ways. For the module itself (`of_a_read`) an import is what the name is, whatever else binds it, but where the import may fail. For another file that takes the name
(`of_the_module`) each statement that binds it may be the one, so the class that the module defines counts beside the import, and the base may be something else than an enumeration.

## Fix

Not decided here. The second reading is the strict one that a ban needs: whoever takes `run` from a module that imports it and defines one of its own may call either. So the question is which of the two a base is to be read by, and whether for every
word or for this one. `extend` (task 5 of the plan) asks the same of a base, and is to answer as `have_type_hints()` does.

## Verification

- [ ] Red first, by `violations()` and by `eess check`: `There.ONE` is answered as `Here.ONE` is.
- [ ] The recorded sets of `not_call` answer as before, or each that moves is told.
