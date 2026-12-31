# Bug 1234: py: `except held.Error`, where `held` is what a call gives, is passed over in silence

## Status

- **State:** Rejected — 2026-12-30, the day it was filed: the behaviour is intended. It is the limit that [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 40, chose for what an object holds, and `docs/python.md` states it (`except self.errors:  # not seen`)
- **Severity:** Medium as filed: a false green, in a rare form. The bare name of the same call is told as not known.
- **Origin:** met · 2026-12-30, the review of [proposal 045](../../proposals/045-py-a-class-is-a-subject-of-its-own.md), on eess-py 1.1.2
- **Reported:** 2026-12-30

## Symptom

```python
held = make()
Plain = make()

try: ...
except held.Error: raise   # nothing is said

try: ...
except Plain: raise        # whether `except Plain` catches broadly is not known: what `Plain` holds is not read
```

`except_handlers(p).that().catch_broadly().should().not_exist()` neither selects the first handler nor says that it cannot tell. Run on eess-py 1.1.2 and Python 3.13.

## Root cause

A member of a name does not carry on that the name is a value nobody reads (`Node::Part`, `native/crates/eess-py-native/src/names/walk.rs:556`), by the reviewer's reading.

## Why it stays

Counted before anything was built, by a reader over Python's `ast`: the handlers that name something taken of a value (of what a call gives, of a parameter, of `self`, of a name that is unpacked).

| read                                   | handlers | such |
| -------------------------------------- | -------- | ---- |
| the projects of the wide comparison    | 3,518    | 44   |
| 161 applications, 28 of which have one | 43,174   | 362  |

Upper bounds, since a handler that logs or raises may pass all the same. Nearly all name one narrow exception: `User.DoesNotExist`, `self.model.DoesNotExist`, `queryset.model.DoesNotExist`. Told as not known, each would be a finding that nothing
waives, and that says to name the exception in the handler, which is what the handler does.

**What would reopen it:** a rule, or an adopter, with a broad exception behind such a name.

## What was built instead

`names/` now tells the two apart (`Valued`, `native/crates/eess-py-native/src/names.rs`): a value, and what is taken of one. `extend` needs the second, for `class Model(db.Model)` ([plan 1235](../../plans/completed/1235-eess-py-a-class-is-a-subject-of-its-own.md), task 5). `except_handlers` asks for the first alone.

## Verification

- [x] The limit is held by the recorded set `handlers`: `except self.kinds` and `except errors.HELD.kinds` in its `app/unread.py`, which Python runs and which catch every exception, are listed as limits, and the recording stops if one is found or is
      none. The sabotage row `handlers: what is taken of a value is not known` breaks it.
- [x] `what_is_taken_of_a_value_is_told_from_the_value` in `native/crates/eess-py-native/src/names/tests.rs`, 14 reads.

Deferred: none
