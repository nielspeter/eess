# Bug 0993: a function of a package that imports the package's own module before its name is bound passes

## Status

- **State:** Rejected — 2026-12-25, out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25): where the shape fails, Python cannot import the package, and code that Python cannot import is not eess-py's to judge; the one project of 314 that has the shape loads.
- **Severity:** High by the board's scale, for it is a false pass of `be_free_of_cycles()`. The corpus has the shape in one project of 314: 86 imports in 7 files, all of which load, for each binds what the others
  take before it calls the function.
- **Origin:** self-found · comparing two forms of [bug 0979](../fixed/0979-a-circular-import-by-a-read-of-a-package-passes.md) over the corpus. It was there before both.
- **Reported:** 2026-12-23

## Symptom

```python
# app/__init__.py
def load():
    from . import one

    return 1


one = load()
ns = 1
# app/one.py
from app import ns
```

`modules(project()).should().be_free_of_cycles()` is green. Python 3.12 to 3.15 refuse `import app`: `ImportError: cannot import name 'ns' from partially initialized module 'app' (most likely due to a circular import)`.

| In `app/__init__.py`                                   | Rule      | Python 3.12 to 3.15 |
| ------------------------------------------------------ | --------- | ------------------- |
| as above, `one = load()` after the function            | **green** | raises              |
| the same with `from app import one`                    | **green** | raises              |
| the same with `import app.one`                         | a finding | raises              |
| the same, with nothing in the package that binds `one` | a finding | raises              |
| `from . import one` at the top, `one = 1` below it     | a finding | raises              |
| `one = 1` above the function that imports it           | green     | loads               |

A rule that forbids the module by `not_import` finds the first two. The rule against cycles alone passes them.

## Root cause

What the package binds "whenever it runs, and never the module" (`Takes::Bound`, `native/crates/eess-py-native/src/modules.rs`) counts as no import in the rule against cycles. That is right of whoever
imports the package from outside, and of a function that is called once the package has run to its end. A function that the package calls while it runs has only what is bound by then, and before that line
the name is the module. `runs` (`bindings.rs`) reads an import of the module's own top level that way, by what stands above it, and leaves out each that is in a function.

The law `a_cycle_goes_by_the_imports_that_not_import_finds` cannot see it: it asks that each import found on a cycle goes by what `not_import` finds, and not that every cycle of those is found.
The reference evaluator passes it as the engine does, so no comparison of the two sees it either.

## Verification

- [x] dropped-on-purpose — code that Python cannot import is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Red first, through `.check()`: the first two rows of the table, on Python 3.12 to 3.15.
- [x] dropped-on-purpose — code that Python cannot import is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Green still: the last row, and the first with `ignoring="deferred-imports"`.
- [x] dropped-on-purpose — code that Python cannot import is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Counted over the corpus before and after: the one project that has the shape loads, and will have findings.
