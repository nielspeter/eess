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

`outer` takes `la4` by two `*` imports, of `.inner` and of `low`, and each gives it for certain (`inner` by its own `*` of `low`).
The names walk read a name that two `*` imports give as in doubt, whichever they gave
(`starred.sure.len() < 2` in `native/crates/eess-py-native/src/names/ways.rs`; `len(held["sure"]) > 1` in
`native/conformance/record/py/names.py`). So `la4` was not known to be `typing.TypeVar`, and `ob11` was asked for a hint. One `*`, or
two that give the name otherwise than both for certain, was read right.

## Fix

Not built: tried in pull request #402, and dropped by the review of it, which Python decided.

Python binds a name that several `*` imports give from the last that has run when the name is read. The reading tried was that the last
`*` decides, where it is a statement of the module's top and its module binds the name on every way. That is right for a read that runs
after the module has finished importing. It is wrong for a read that runs before the last `*` has: a call between the `*` imports, a
default argument there, or a function called during the import. Python calls the first `*`'s function in each, and the reading named
the last's. Each became a false green, where the base reads a cause. The probes are now rule cases of the set `calls` ("a call between
two star imports that give the name", "a default argument between …", "a function called between …"), each a cause, as Python
allows.

The reading that would hold places each read: a read at the module's top after the last `*` (with the defaults and decorators of a
definition placed there), or in the body of a function or class defined after it, may take the last `*`'s binding. Anything earlier stays
in doubt. The names walk works out a name's ways once per module and name (`add_stars` in
`native/crates/eess-py-native/src/names/ways.rs`), and a read carries no position into it. So placing a read relative to the last `*`
needs each reference mapped to its outermost enclosing definition statement, on both sides. That is not a reading of the facts'
positions as they stand, and it is left for a design of its own.

**Severity, measured.** A false red on both sides, never a pass: a type a call declares, by a maker two `*` imports give, is asked for a
type hint (`haveTypeHints`). The cost that remains is the random step. Seed 8601's elements step is red on `eess-py`, project 72, and a CI
run that draws it goes red.

**The generator now makes the review's shape.** `twin_call`, in the names projects that `start` imports, calls `util()` between
`from twin_one import *` and `from twin_two import *`. `twin_one.util` is among the names the project asks for
(`native/conformance/record/py/random_names.py`). With the dropped reading, seed 848's names step is red in all 10 projects ("`util`
is `twin_one.util`, and it is not found", Python's run); on the base reading it passes.

## Verification

- [ ] A reading that places each read relative to the last `*`, decided by Python, on both sides
- [ ] Seed 8601's elements step passes
