# Bug 1000: a name from a module that does not parse passes once the file is left out

## Status

- **State:** Fixed — 2026-12-26, with [bug 1006](./1006-a-call-of-a-name-that-only-an-unread-star-module-could-bind-passes.md), by one change at the walk of names.
- **Severity:** High: a false green, and eess-py's own remedy leads there. The finding on the file that does not parse says to leave it out with `ignore`; the rule that then runs over the
  rest passes over every name taken from it. How often projects do this is not counted.
- **Origin:** self-found, in the review of [bug 0969](./0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md). It is older than that fix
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
found and has no facts keeps the rule that was there before [bug 0969](./0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md): a cause only where the last part of the name is the one asked for. The reference
evaluator does the same, so no comparison is red. The recorded verdict on it (`calls`, "a decorator's name that a file with no facts may bind") says that the file says so itself. That holds while the file is in the
project, and while the rule selects it.

## What a fix has to settle

- The module is found, in the project, so whose it is need not be asked: a cause at each use, as for a module of the project's that is not found.
- What the cause says to do, for "leave it out" has been done. Correct the file, or run the rules on the Python it is written for.
- The recorded verdict above changes with it, by hand, and why.

## Fix

A dotted name that lies in a source of the project that is found and not read (a `.py` that does not parse, or is not UTF-8) is a gap that is open for any name, as [bug 0969](./0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md) made the gap of a module of the project that is not found: "`app.marks`, which it comes from, is a module of the project that is not read; correct the file, or run the rules on the Python that it is written for" (`Lies::Unread` and `Gap::unread`, `native/crates/eess-py-native/src/names/walk.rs` and `meant.rs`; `lies` and `source_is_unread` in the reference evaluator). It is made at the walk, so every way to the module ends there: `from m import name`, `import m` and `m.name`, `from package import m`, and a `*` import ([bug 1006](./1006-a-call-of-a-name-that-only-an-unread-star-module-could-bind-passes.md)).

What settles the three points above: whose the module is is asked by its owner alone (the project's); the cause says to correct the file or to run the rules on the Python it is written for; and the recorded verdict "a decorator's name that a file with no facts may bind" keeps its answer, for its file takes nothing from the unread one.

A module of the project with no source (an extension module) and a library's module are passed over as before: only a source that nobody could read is a doubt. The first is a stated limit (`docs/python.md`) and [bug 1008](../1008-a-module-of-the-project-with-no-source-is-passed-over.md). The count over the corpus is in [bug 1006](./1006-a-call-of-a-name-that-only-an-unread-star-module-could-bind-passes.md).

## Verification

- [x] Red first, through `.check()`: the four rules of the table, for a module that does not parse and one that is not UTF-8, by an import of the name and by a `*` import, with the file left out by `ignore` (`packages/py/tests/test_unread.py`, sixteen cases, red on the base's wheel).
- [x] Where the file parses and `ignore` leaves it out, the name is followed and found, as before (the same file).
- [x] Recorded: `calls`, the rules over `broken/` named "… a module that does not parse" and "… of another name than the one asked for …"; `handlers`, "a name from a module of the project that does not parse", for a rule that asks for the name itself.
- [x] A library's module that does not parse, and a module that has no source — dropped on purpose: the stated limit (`calls`, "a called name imported from a library's module that does not parse"; `handlers`, "a name from a module of the project that has no source").
