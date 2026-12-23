# Bug 0996: a name from a module that does not parse passes once the file is left out

## Status

- **State:** Draft
- **Severity:** High: a false green, and eess-py's own remedy leads there. The finding on the file that does not parse says to leave it out with `ignore`; the rule that then runs over the
  rest passes over every name taken from it. How often projects do this is not counted.
- **Origin:** self-found, in the review of [bug 0969](./fixed/0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md). It is older than that fix
- **Reported:** 2026-12-24

## Symptom

```python
# app/marks.py, which does not parse on the Python that runs the rules
from functools import cache as mark
def (:

# app/uses.py
from app.marks import mark


@mark
def of_b(x: int) -> None: ...


mark(len)
```

| the project                                                      | rule                                                    | said                                                                                                          |
| ---------------------------------------------------------------- | ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| `project(".")`                                                   | each of the four below                                  | red: "`app/marks.py` cannot be parsed", and "Correct it, or leave it out: `project(ignore=["app/marks.py"])`" |
| `project(".", ignore=["app/marks.py"])`                          | `have_decorator("functools.cache")` … `.expect_empty()` | **green**, none examined                                                                                      |
| the same                                                         | `call("functools.cache")` … `.expect_empty()`           | **green**, none examined                                                                                      |
| the same                                                         | `not_call("functools.cache")`                           | **green**, two examined                                                                                       |
| the same                                                         | `not_read("functools.cache")`                           | **green**, four examined                                                                                      |
| `project(".")`, the rule narrowed by `.reside_in("app/uses.py")` | each of the four                                        | **green**, the same counts                                                                                    |

Measured on Python 3.14. A file in newer syntax than the Python that runs the rules is the ordinary way to have one: `x = t'{1}'` on 3.12.
Where `app/marks.py` parses and `ignore` leaves it out, the four rules follow it and find `functools.cache`, so an author has no reason to think that `ignore` hides what a file gives.

## Root cause

A name keeps why its module is not known only where nothing holds the module (`Gap::lacked`, set for `Thing::Unplaced` alone in `gaps_of`, `native/crates/eess-py-native/src/names/ways.rs`). A module that is
found and has no facts keeps the rule that was there before [bug 0969](./fixed/0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md): a cause only where the last part of the name is the one asked for. The reference
evaluator does the same, so no comparison is red. The recorded verdict on it (`calls`, "a decorator's name that a file with no facts may bind") says that the file says so itself. That holds while the file is in the
project, and while the rule selects it.

## What a fix has to settle

- The module is found, in the project, so whose it is need not be asked: a cause at each use, as for a module of the project's that is not found.
- What the cause says to do, for "leave it out" has been done. Correct the file, or run the rules on the Python it is written for.
- The recorded verdict above changes with it, by hand, and why.
