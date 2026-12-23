# Bug 0969: a name taken from a module nobody finds is said to be none of those asked for

## Status

- **State:** Draft
- **Severity:** High: a false green. `have_decorator` leaves such a function out and tells nothing, so `.expect_empty()` passes over it; `not_call` and
  `not_read` pass over such a name too. The engine knows that it cannot see the module, and the import rules say so of the same import.
- **Origin:** self-found · the review of [bug 0960](./fixed/0960-what-only-an-outer-run-selects-is-not-counted.md) found it with `have_decorator`
- **Reported:** 2026-12-23

## Symptom

A workspace of two members. `marks_x` lies in the tests of `apps/a`, and a test of `apps/b` imports it, which pytest run from `apps/b` does not find:

```python
# apps/a/tests/marks_x.py
from functools import cache as mark

# apps/b/tests/test_b.py
from marks_x import mark


@mark
def of_b(x: int) -> None: ...
```

Over `project(".", runs="members")`:

| the rule                                                                           | said                                                                                                    |
| ---------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `functions(…).that().have_decorator("functools.cache")` … `.expect_empty()`        | **green**, none examined, no cause                                                                      |
| `modules(…).that().reside_in("apps/b/**").should().not_import(files("apps/a/**"))` | red: "what `from marks_x import mark` imports is not known: only another run of pytest finds `marks_x`" |

With `runs="together"`, where `marks_x` is found, the first rule is red, one examined.

It takes no workspace. With one file, and a module that nothing holds:

```python
from nowhere_x import cache, mark


@mark
def other(x: int) -> None: ...


@cache
def same(x: int) -> None: ...


mark(len)
cache(len)
```

| the rule                                                | said                            |
| ------------------------------------------------------- | ------------------------------- |
| `functions(…).that().have_decorator("functools.cache")` | selects none, no cause          |
| `calls(…).should().not_call("functools.cache")`         | **green**, four calls examined  |
| `references(…).should().not_read("functools.cache")`    | **green**, eight reads examined |

## Root cause

Two answers of `Meant::in_a_gap` (`native/crates/eess-py-native/src/names/meant.rs`), and the reference evaluator gives both alike, so no comparison is red:

- A name that is taken from a module nobody finds is a cause only where its last part is the one asked for. `mark` is not `cache`, so it is none, whatever `marks_x`
  gives by that name.
- Where the last part is the one asked for, the module's own name may settle it (`Modules::settles`): `nowhere_x` cannot be `functools`. That is right of what an
  import imports. A module also hands on what it imports, and then `nowhere_x.cache` may be `functools.cache`.

## What a fix has to settle

A cause at each name from such a module would be right and may be loud: a project with one optional package not installed would get one for each call of a name from it,
of every `not_call` it has. [The guide](../../docs/python.md) asks the author to install what the project imports, for a rule cannot tell what an uninstalled package is.
It does not say that a rule passes over it.

So the causes are to be counted first, over the projects of the wide comparison. In a workspace the author can install nothing: there the module is in the project, eess-py knows
where, and that part may go first.
