# Bug 0977: a name imported past the top-level package is said to be none of those asked for

## Status

- **State:** Draft
- **Severity:** Medium: a false green, where the import rules say of the same import that it is not known. Python raises at such an import from the roots
  eess-py was given, so it takes a file that runs under a root it was not given.
- **Origin:** self-found, in the fix of [bug 0969](./fixed/0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md), which left it out
- **Reported:** 2026-12-23

## Symptom

```python
# app/sub/past.py
from ....gone import mark


@mark
def kept(x: int) -> None: ...


mark("A")
```

| the rule over that file                                              | said                                                                                                               |
| -------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| `calls(…).should().not_call("os.getenv")`                            | **green**, two examined                                                                                            |
| `references(…).should().not_read("os.getenv")`                       | **green**, three examined                                                                                          |
| `functions(…).have_decorator("functools.cache")` … `.expect_empty()` | **green**, none examined                                                                                           |
| `modules(…).should().not_import(modules_named("os"))`                | red: "what `from ....gone import mark` imports is not known: it goes past the top-level package, or its file is …" |

Where the rule asks for a name that ends in `mark`, it is a cause already ("`mark` is imported past the top-level package").

## Root cause

`Ways::add_past` (`native/crates/eess-py-native/src/names/ways.rs`) says a gap that is asked of the last part of a name alone, as every gap was before [bug 0969](./fixed/0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md). There is
no name of a module to say whose it is.

## What a fix has to settle

Counted with a build that said a cause of each, over the projects of [bug 0969](./fixed/0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md)'s table, with the twelve names it has: 829 more calls and 1,167 more reads in the five projects of the
wide comparison, nearly all of them `from ..x import y` in tests of pydantic's that no root of the comparison holds; 2 and 4 in the 285 packages; 2,043 calls in the
corpus. So it is loud where a root is missing, and one remedy, the root, would answer most. Whether the cause can name that root is to be found out first.
