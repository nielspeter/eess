# Bug 1288: py: a module that gives a builtin's name to itself is not read as handing the builtin on

## Status

- **State:** Draft. Confirmed by a run on Python 3.12 to 3.15; no project that meets it is known.
- **Severity:** Low: `extend` misses a class and says nothing, for a rule that names the class by such a module's name. No application of the 185 that the review scanned has `exceptiongroup.ExceptionGroup` as a base. 12 of 6,662 names under which 178 installed libraries hand on a class are of this form, none of them a class that an application would name (`urllib3.connection.ConnectionError`, `requests.compat.str`).
- **Origin:** met · 2026-12-31, the review of [plan 1235](../plans/completed/1235-eess-py-a-class-is-a-subject-of-its-own.md), tasks 5 to 7
- **Reported:** 2026-12-31

## Symptom

`exceptiongroup` gives the builtin's name to itself where Python has the builtin:

```python
# exceptiongroup/__init__.py
if sys.version_info < (3, 11):
    from ._exceptions import BaseExceptionGroup, ExceptionGroup
else:
    BaseExceptionGroup = BaseExceptionGroup
    ExceptionGroup = ExceptionGroup
```

```python
# app/faults.py
import exceptiongroup


class OfPackage(exceptiongroup.ExceptionGroup): ...


class OfBuiltin(ExceptionGroup): ...
```

`classes(p).that().extend("exceptiongroup.ExceptionGroup").should().not_exist()` finds `OfPackage` and says nothing of `OfBuiltin`. On Python 3.12 to 3.15 the two names are one object.

A name that a package gives another class by, `Kind = enum.Enum`, is followed since the review.

## Root cause

`ExceptionGroup = ExceptionGroup` reads the builtin the first time that it runs. A name that is given itself is read as one that nothing says more of, and the import in the other branch is then all that the name is. Where the name is a base in another file, the reason is said
("is bound only where a condition holds, and is the builtin where it does not"); where the rule names it, that is lost.

## Workaround

Name both: `extend("exceptiongroup.ExceptionGroup", "ExceptionGroup")`.

## Verification

- [ ] A recorded rule with a package under `site/` that gives a builtin's name to itself by a condition, and that name in `extended`, so that `__mro__` is asked.
