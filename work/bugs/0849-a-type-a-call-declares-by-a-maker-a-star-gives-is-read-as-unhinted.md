# Bug 0849: a type a call declares, by a maker a `*` gives, is read as needing a hint

## Status

- **State:** Draft
- **Severity:** Low. Measured: a false red on both sides. Python says the name is a `TypeVar`, and `haveTypeHints` asks no hint of a
  type a call declares, yet the engine and the evaluator both report it. The cost is a red random step on `eess-py` itself: Python's
  run of the elements (`ran_as_hinted`) stops the evaluator at seed 8601, so a CI run that draws that seed goes red.
- **Origin:** self-found · the random step, while building the re-check of pull request #401, on `origin/eess-py` (8cd60822), 2026-12-19
- **Reported:** 2026-12-19

## Symptom

Seed 8601, the elements step, project 72:

```text
elements 72: 1 names Python has otherwise than the evaluator reads them:
pack.outer:36 ob11: whether it is a type declared by a call is read otherwise
```

```python
# low.py
try:
    from typing import TypeVar as la4
except ImportError:
    from typing_extensions import TypeVar as la4
lc6 = la4('lc6')

# pack/inner.py
from low import *

# pack/outer.py
from .inner import *
from low import *
ob11 = la4('ob11')
```

Python 3.13: `ob11` is a `TypeVar`, and `outer`'s `la4` is `typing.TypeVar`. With `variables(…).that().resideIn("pack/outer.py").should().haveTypeHints()`, both the engine and the evaluator report "`ob11` has no type hint". In `low` itself, `lc6 = la4('lc6')` is read as declared by a call, and is not reported. The two sides agree, so the comparison between them does not see it; Python's run does. The same happens with the evaluator of `origin/eess-py`, so it is not this branch's.

## Reproduction

`random_rules.py python3.12 --seed 8601 --projects 80 --only-elements`, from `native/conformance/record/py`. The project is
`elements-72` under `--keep`. Its `runs` folder, as a set with the rule above, gives the engine's answer through the seam's `judge`
example.

## Root cause

Not looked into beyond where it shows. What declares a type is asked by the call's name (`DECLARES`, through `Project.asks` on the
evaluator's side, and the engine's reading of the same). Here the name is one a `*` import gives, from a module that binds it under a
`try` to `typing.TypeVar` or `typing_extensions.TypeVar`. A `*` of that binding is not followed to either.

## Fix

Not designed. Follow a name a `*` gives to the binding it gives, and read an import of the same name under `try` and in its handler as
either of two declaring callables. Do it on both sides, decided by Python. The generator already makes the shape (`maker`/`declared` in
`native/conformance/record/py/random_elements.py`, the `try` form of the maker).

## Verification

- [ ] Red test written first, by Python: `ob11`'s module as a case of `haveTypeHints`
- [ ] Seed 8601's elements step passes
