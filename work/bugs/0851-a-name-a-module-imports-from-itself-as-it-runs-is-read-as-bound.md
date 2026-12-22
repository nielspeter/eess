# Bug 0851: a name a module imports from itself as it runs, bound above only on some ways, is read as bound

## Status

- **State:** Draft
- **Severity:** High. Measured: a false green on `eess-py`. A module that cannot even be imported passes `onlyImport`, and so does
  its importer: the name is read as bound while Python raises `ImportError`. It also reddens a CI run whose random step draws seed 8484
  (project 23 of the rules step), where Python's run of the imports stops the evaluator.
- **Origin:** self-found · the random step, while building the re-check of pull request #402, 2026-12-19
- **Reported:** 2026-12-19

## Symptom

```python
# selfimp/util.py
if not __name__:
    X = 1
from .util import X
```

Python 3.13: `import selfimp.util` raises `ImportError: cannot import name 'X' from partially initialized module 'selfimp.util'`, and so
does `from selfimp.util import X`. On `eess-py`'s engine, with the evaluator agreeing:

| rule                                                                                                                       | Python                         | engine    |
| -------------------------------------------------------------------------------------------------------------------------- | ------------------------------ | --------- |
| `onlyImport(files("src/selfimp/util.py"))` over `selfimp/util.py`                                                          | the module's own import raises | **green** |
| `onlyImport(files("src/selfimp/util.py", "src/selfimp/__init__.py"))` over a module that does `from selfimp.util import X` | raises                         | **green** |

The random step met it in another form: `from .util import X` inside `util.py`, under `if TYPE_CHECKING:`. There, Python's run of that
import, made on its own, raises, and the reading says it binds.

## Reproduction

The module above, as a set in the form of `native/conformance/cases/py-rules/cycles`, judged by the seam's `judge` example; and
`random_rules.py python3.12 --seed 8484 --number 23` from `native/conformance/record/py`.

## Root cause

[Bug 0840](./fixed/0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md) reads a name
that the module asked binds only on some ways as not known (`binds_taken`, the evaluator's `bound_taken`). It excludes the module that
is running the import ("what the module asks of itself as it runs is read as `bound` reads it"). There, what is bound above the
import's line (`binds_otherwise` with `above`) is read as bound for certain, though a binding above may sit under a condition that does
not hold.

## Fix

Not designed. Ask, of the module that runs the import, whether the statements above the import's line bind the name on every way, by [bug 0840](./fixed/0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)'s reading cut at that line, on both sides; and decide it by Python. This needs no new fact: it reads what a module binds above a
line as it runs. [Bug 0850](./fixed/0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md)'s `stores`
reading is about names set from outside a module, so the two do not share a reading. Part of the fix is the generator: it already makes
the shape by combination (seed 8484), and should make it on purpose.

## Verification

- [ ] Red test written first, by Python: both rules above, as cases
- [ ] The random generator makes a module that imports a name from itself below a conditional binding, and seed 8484's rules step
      passes
