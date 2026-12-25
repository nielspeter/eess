# Bug 0978: a caught class of a module nobody finds is said to be no broad one

## Status

- **State:** Draft
- **Severity:** Medium: a false green. `catch_broadly()` leaves such a handler out and tells nothing, so `.expect_empty()` passes over it.
- **Origin:** self-found, in the fix of [bug 0969](./fixed/0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md), whose
  scope was `have_decorator`, `call`, `not_call` and `not_read`
- **Reported:** 2026-12-23

## Symptom

`tools` is no root of the project:

```python
# tools/errors_x.py
Boom = Exception

# app/caught.py
from errors_x import Boom

try:
    print("a")
except Boom:
    pass
```

| `except_handlers(p).that().catch_broadly()` … | `project(".")`           | `project(".", script_dirs=["tools"])` |
| --------------------------------------------- | ------------------------ | ------------------------------------- |
| `.should().expect_empty()`                    | **green**, none examined | red, one examined                     |

`.should().not_be_silent()` over the same handlers is red both times, in the first for examining nothing; with one other broad handler in the project it is green, and this
one is not said.

## Root cause

What a handler catches is asked of a name as `not_call` asks (`native/crates/eess-py-native/src/handlers.rs`), and the answer for a module nobody finds is a cause only
where the last part of the name is `Exception` or `BaseException`. [Bug 0969](./fixed/0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md) gave four doors a second question, whether the module is the project's own
(`Asked::of_the_lacked_too`, `src/names/meant.rs`), and not this one.

## What a fix has to settle

How often it says a cause: `except` of a class that a generated or an unbuilt module of the project's gives is common, and none of these has been counted.
