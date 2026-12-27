# Bug 0851: a name a module imports from itself as it runs, bound above only on some ways, is read as bound

## Status

- **State:** Fixed — 2026-12-22, on the branch `eess-py-self-import`: a module that imports a name from itself has what it bound on every way to that line, on both sides.
- **Severity:** High. Measured: a false green on `eess-py`. A module that cannot even be imported passes `onlyImport`, and so does
  its importer: the name is read as bound while Python raises `ImportError`. It also reddens a CI run whose random step draws seed 8484
  (project 23 of the rules step), where Python's run of the imports stops the evaluator.
- **Origin:** self-found · the random step, while building the re-check of pull request #402, 2026-12-19
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-22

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

[Bug 0840](./0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md) reads a name
that the module asked binds only on some ways as not known (`binds_taken`, the evaluator's `bound_taken`). It excludes the module that
is running the import ("what the module asks of itself as it runs is read as `bound` reads it"). There, what is bound above the
import's line (`binds_otherwise` with `above`) is read as bound for certain, though a binding above may sit under a condition that does
not hold.

## Fix

Decided by Python first: 60 shapes of a module that imports a name from itself, each run by CPython 3.12 to 3.15, which agree on every
one. Before, 26 of the 72 readings asked of the first 36 passed where Python raises; now none does, and the two sides agree on all.

**The module running the import** is asked whether it bound the name on every way _to the import's line_ (`Ways::reached`; the
evaluator's `Ways.reached`): [bug 0840](./0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)'s
reading, cut there, in whatever block the import is. In a branch, a `with` or a `case`, what the block bound above the line counts. In an
`except` or a `finally`, nothing the `try` bound does, for it may have raised first, and what it took away is gone; nor does the name the handler catches as, which is gone where the handler ends. In a loop, what a round
before may have taken away is gone. A class's body binds the class's names, not the module's.

**Whoever imports from such a module** is asked of the whole of it, and there an import of the module's own name was read as a binding. It
binds nothing that was not bound: it gives the name or raises. So `from .util import X` in `util.py` no longer makes `X` certain. Two
exceptions, each Python's: where a `try` around it catches the `ImportError`, it has given the name or gone to the handler, which keeps the
idiom `try: from . import x` / `except ImportError: x = None` certain (`except ModuleNotFoundError` does not catch it, `except Exception`
does); and `from .util import Y as X` binds `X` where `Y` was bound on every way to it.

**What a `*` import gives** the module is its name until a statement takes it away (`del X`, the end of an `except … as X`): asked by the same
reading, begun with the name bound (`Asked::given`). My first version did not ask, and turned `from .gives import *`, `del X` and a guarded
import of `X` from the module itself from red to green, where Python raises for whoever imports `X`: found by the review of pull request
#405.

**Which way each reading moves:** toward not known, a cause, and never toward bound. Of the recorded answers of the fourteen sets, none
moved. Where a name is bound only by a call, a handler or a condition that holds, Python binds it and the answer is a cause: `type_checking`,
`set_by_a_function`, `bound_after` and the like, listed in the case's note.

**Cases,** in `cycles`: "what a module imports from itself as it runs, their own files allowed", and "what is imported from a module that
imports from itself, their files allowed", over the packages `selfs` and `takes_selfs`, their verdicts written by hand from what Python did.

**Generator:** one module in sixteen imports a name from itself, below a binding that holds on every way or only on some (`ABOVE`,
`OF_ITSELF`). With the old reading, seed 8520's project 21 stops the evaluator; on the fix it passes. So does seed 8484's project 23, made by
the generator as it was. The random step's own law, that two imports of one
file are answered alike, passes over the finding that says a module sets, or may set, its own `__package__`
([bug 0846](./0846-a-package-a-module-sets-through-its-globals-is-not-read.md)), as over what else is said of the way to a file and not of the file: found by CI's
seed 194678597, project 54, on the base.

**The law of the rules** (`two_imports_of_one_file_are_answered_alike`) leaves out a module's import of its own name as it runs: it has what it
bound above, and whoever imports it what it ends with, which are two questions. One in a function stays in.

**Sabotage rows:** 28, "itself: …". The row "binds: a with binds on every way by its body" named a function that is gone, and would have
gone red by not compiling: it names the new one.

## Not in this fix

- `from .m import *` of the module itself, where its `__all__` lists a name it has not bound yet: a `*` of a plain module names the module
  alone, a limit [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) states.
- Whoever imports from a module is not asked whether that module loads: where its import of itself raises, the finding is there, and not at
  the importer's.
- An import in a class's body is read as the module's own ([bug 0880](../0880-an-import-in-a-class-s-body-is-read-as-the-module-s-own.md)), and a branch that raises as a way that does not bind
  ([bug 0881](../0881-a-branch-that-raises-is-read-as-a-way-that-does-not-bind.md)): both older, found by the same review.
- A name bound only by a function or a class that says it is `global` is read as bound, whether or not that runs, or takes it away again:
  [bug 0852](../0852-a-name-set-only-through-global-is-read-as-bound.md).

## Verification

- [x] Red test written first, by Python: both rules above, as cases (`selfs/cond_above.py` and its importer), green on the engine and the
      evaluator of the base.
- [x] The random generator makes a module that imports a name from itself below a conditional binding (seed 8520, project 21, red on the
      old reading), and seed 8484's rules step passes.

Deferred: the names set through `global` → [bug 0852](../0852-a-name-set-only-through-global-is-read-as-bound.md); an import in a class's body → [bug 0880](../0880-an-import-in-a-class-s-body-is-read-as-the-module-s-own.md); a branch that raises → [bug 0881](../0881-a-branch-that-raises-is-read-as-a-way-that-does-not-bind.md)
