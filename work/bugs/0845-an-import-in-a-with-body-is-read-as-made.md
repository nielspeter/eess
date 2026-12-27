# Bug 0845: an import in a `with` body is read as made

## Status

- **State:** Draft
- **Severity:** Low — measured, not guessed. In the five rules below, reading such an import as made gives only false reds. Where
  Python does run the import, the red is true. The one way reading it as made could pass a rule is through what the module binds, and
  [bug 0840](./fixed/0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md) closes
  that on this branch. The cost is a generator shape the random step cannot make while this stands (below).
- **Origin:** self-found · the random step, while building the re-check of pull request #401 (the branch of
  [bug 0842](./fixed/0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md)), 2026-12-19
- **Reported:** 2026-12-19

## Symptom

A context manager may swallow what raised in its body (`contextlib.suppress`, or any `__exit__` that returns true). An import later
in that body then never runs. The engine and the evaluator read every import a module makes as made, whatever block holds it; no fact
says that a `with` holds it. A `try` with an `ImportError` handler is marked (`try_import_error`), and an import there is read as one
that may not load.

```python
# w/__init__.py
import contextlib

with contextlib.suppress(ZeroDivisionError):
    1 / 0
    from . import late
```

`w/late.py` is `import w`. Python 3.13 loads only `w`, and never runs the import of `late`. The engine on this branch:

| rule                                                                                                                                               | Python                                       | engine                                                                         |
| -------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------- | ------------------------------------------------------------------------------ |
| `beFreeOfCycles` over `src/w/**`                                                                                                                   | no cycle                                     | red: line 5 of `w/__init__.py`, line 1 of `w/late.py`, back to `w/__init__.py` |
| `onlyImport(files("src/w/__init__.py"))` of `w/__init__.py`                                                                                        | imports no module of the project             | red: "imports `w.late`"                                                        |
| `notImport(files("src/w/late.py"))` of a file that does `from w import *`                                                                          | the `*` takes no `w.late`                    | red: "imports `w.late`"                                                        |
| `notImport(files("src/b/util.py"))` of `from b import util`, where `b/__init__.py` binds `util` from `.impl` only after `1 / 0` in the same `with` | imports `b.util`: the binding was never made | red, rightly                                                                   |
| `onlyImport(files("src/b/__init__.py", "src/b/impl.py"))` of the same import                                                                       | imports `b.util`                             | red, rightly                                                                   |

A dependency read as made where Python does not make it adds a link. A rule over links can then only fail more: a false red, never a
pass. What would pass is a binding read as made, which takes the binding rather than the submodule, the fourth row. Before [bug 0840](./fixed/0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)'s
`with` reading on this branch, that was a false green. Now a `with` binds on every way only by its `as` targets, so the binding is not
known, and the import takes either.

The same reading also meets an import that runs and fails under `suppress(ImportError)`. A `try` marks that case and a `with` does
not. That is how the random step met it: seed 8503 project 71. There, `lib/__init__.py` imports `lib.util` under
`suppress(ImportError)`, `lib/util.so` is a file the generator writes that does not load, and Python's run of `from lib import *` takes
no `lib.util`, where the reading depends on it for certain.

## Reproduction

The fixtures above, as a set in the form of `native/conformance/cases/py-rules/cycles`. The engine's answer comes from the seam's
`judge` example, Python's from a fresh interpreter per import.

## Root cause

The facts have no field for an import inside a `with` (`ImportContext` in `native/crates/eess-py-native/src/facts.rs`, and the facts
recorder in `native/conformance/record/py/facts.py`). So every reading takes it as made: the links of a cycle, what a module imports,
and which of a package's modules its `__init__` loads for a `*`.

## Fix

Not designed. A fact that a `with` body holds the import, read where `try_import_error` is read. Either any `with` (any `__exit__` may
return true), or only one whose context manager may swallow an error before it. Python decides which. It is a facts change on both sides,
with the facts cases recorded again.

Part of the fix is the generator. [Bug 0842](./fixed/0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md) added the shape `from {t} import {m}` under `contextlib.suppress(ImportError)` to `INITS`
(`native/conformance/record/py/random_rules.py`). It was narrowed to `from {t} import X as {m}` on the branch of pull request #401,
because it met this reading (seed 8503 project 71). The fix restores `from {t} import {m}` there.

## Verification

- [ ] Red test written first, by Python: the three false reds above, as rule cases
- [ ] The generator makes `from {t} import {m}` under `suppress` again, and the random step's oracle passes on it
