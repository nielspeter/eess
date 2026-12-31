# Bug 1293: py: an enumeration that Python makes by a decorator is said to be none

## Status

- **State:** Draft. Reproduced through the public door on Python 3.13.
- **Severity:** Low. The rule fails, and what it advises is right. Only the sentence that gives the reason is untrue, and it takes a name in the list that has no use there.
- **Origin:** met · 2026-12-31, the trial of 2.0
- **Reported:** 2026-12-31

## Symptom

One module, `app.py`:

```python
from http import HTTPStatus

OK = HTTPStatus.OK
```

and one rule:

```python
variables(p).should().have_type_hints(enumerations=["http.HTTPStatus"])
```

Beside the finding on `OK`, the rule says of itself:

> this rule's target have_type_hints(enumerations=["http.HTTPStatus"]) names no enumeration: `http.HTTPStatus` does not extend `enum.Enum`

with the advice to take it out. `issubclass(http.HTTPStatus, enum.Enum)` is `True` on Python 3.12 to 3.15.

## Cause

Python's own source writes the class with a decorator and no base:

```python
@_simple_enum(IntEnum)
class HTTPStatus:
```

The decorator makes the enumeration when the module runs. eess-py reads the bases as the `class` statement writes them ([ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md) rule 8), and there is none.

The standard library writes six public classes so, the same ones on Python 3.12 to 3.15: `http.HTTPStatus`, `http.HTTPMethod`, `enum.EnumCheck`, `pstats.SortKey`, `ssl.TLSVersion` and `uuid.SafeUUID`.

## Why the advice is right all the same

`enumerations` is there for the classes under the name ([bug 1214](./fixed/1214-py-the-members-of-another-packages-enumeration-are-asked-for-hints.md)). An enumeration that has members can have no class under it: `class Mine(HTTPStatus)` is a `TypeError`, "cannot extend". So the name does nothing in the list, and no verdict is wrong without it.

## What would mend it

A sentence that is true of these classes too, in the engine (`native/crates/eess-py-native/src/defined.rs:266`) and in the reference evaluator alike.
