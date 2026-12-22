# Bug 0852: a name a module sets only through `global` is read as bound

## Status

- **State:** Draft
- **Severity:** Medium. Measured: a false green on `eess-py`. An import of the name passes `onlyImport` where Python raises
  `ImportError`. The usual form binds the name at the module's top as well, and is read rightly.
- **Origin:** self-found · deciding the shapes of [bug 0851](./fixed/0851-a-name-a-module-imports-from-itself-as-it-runs-is-read-as-bound.md), 2026-12-22
- **Reported:** 2026-12-22

## Symptom

`from m import X`, with `onlyImport` of `m`'s own file allowed. Python is CPython 3.13; the evaluator agrees with the engine on each.

| `m`                                                          | Python               | engine    |
| ------------------------------------------------------------ | -------------------- | --------- |
| `def f(): global X; X = 1`, and `f` is never called          | raises `ImportError` | **green** |
| the same, `f()` called, but `f` ends with `del X`            | raises `ImportError` | **green** |
| `X = 1`, then `class C: global X; X = 2; del X`              | raises `ImportError` | **green** |
| `X = 1`, then `class C: global X`, an import of `X`, `del X` | raises `ImportError` | **green** |
| `def f(): global X; X = 1`, and `f()`                        | binds                | green     |

## Reproduction

Each module above in the form of `native/conformance/cases/py-rules/cycles`' package `selfs`, with a module that imports `X` from it.

## Root cause

[Bug 0840](./fixed/0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md) leaves out a name
that a function's `global` or a `:=` sets (`is_set_elsewhere` in `native/crates/eess-py-native/src/bindings.rs`, `set_elsewhere` in
`native/conformance/record/py/rules.py`): it is read as bound, whether or not the function runs and whatever it does after.

## Fix

Not designed. A name that nothing at the module's top binds, and a function does through `global`, is bound only if that function was
called: not known, where the names walk does not show a call that always runs. A class's body does run, so what it binds and takes away
through `global` can be read as the module's own statements are. To measure first: how many names of the wide comparison's six projects are
bound only so, for each becomes a cause.

## Verification

- [ ] Red test written first, by Python: each row above, as a case
- [ ] The random generator makes a module whose name is set only through `global`, by a function that is called and by one that is not
