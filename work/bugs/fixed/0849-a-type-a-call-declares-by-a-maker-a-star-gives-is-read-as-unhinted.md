# Bug 0849: a type a call declares, by a maker a `*` gives, is read as needing a hint

## Status

- **State:** Fixed — 2026-12-19, on the branch `eess-py-bindings-2`: of several `*` imports that each give a name for certain, the last decides where it runs whichever way and binds the name on every way, on both sides.
- **Severity:** Low. Measured: a false red on both sides. Python says the name is a `TypeVar`, and `haveTypeHints` asks no hint of a
  type a call declares, yet the engine and the evaluator both report it. The cost is a red random step on `eess-py` itself: Python's
  run of the elements (`ran_as_hinted`) stops the evaluator at seed 8601, so a CI run that draws that seed goes red.
- **Origin:** self-found · the random step, while building the re-check of pull request #401, on `origin/eess-py` (8cd60822), 2026-12-19
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-19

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

Python binds the name from the last of the `*` imports that give it, since each rebinds what it gives. Of several that each give it for
certain, the last now decides, on both sides, where two things hold:

- it runs whichever way the module goes: a statement of the module's top, not one under an `if`, a `try` or a `with`
  (`Modules::star_at_top`, memoised per file; the evaluator's `top_star_lines`);
- its module binds the name on every way through it, by [bug 0840](./0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)'s reading
  ([bug 0840](./0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)'s
  `binds_on_every_way`), or it is `builtins`.

Otherwise the name stays in doubt, as before. Where a reading moves, it moves toward certain, and only on Python's proof: the last
statement of several runs last, and it rebinds the name. An "alternatives" reading was tried first, each `*` a sure way and the read
certain where every one is asked for. It would have named `made_here.other` where Python calls `star_local.other`, and it is not kept.

**Recorded answers that move**, each decided by Python. Two of them were decided as "which of the two comes last is not read":

- in `calls`, "a module by a builtin's name that two star imports may bind": `input.other()` now calls `star_local.other`, the last `*`'s
  binding, as Python does, where it was a cause. The verdict written by hand moves to Python's words.
- in `handlers`, "a star import of builtins after one of a module that has the name": `except Exception` is now the builtin, and the
  handler silent, as Python's `both.Exception is builtins.Exception` says, where it was a cause. The verdict moves likewise.

**Cases:**

- in `variables`, "a type a call declares by a maker two star imports give": green, as Python says `T9` is a `TypeVar`;
- in `calls`, "a name a star import under a condition may give after another": a cause. The last `*` runs only under an `if`, which
  the reading does not follow.

**Generator:** it already makes the shape (`maker`/`declared` in `native/conformance/record/py/random_elements.py`). Seed 8601's
elements step, red on `origin/eess-py` at project 72, is green after.

**Sabotage rows:**

- new: "names: the last of several star imports that give a name decides nothing";
- the existing "ways: a name two `*` imports give is certain" is now held by the conditional case.

## Verification

- [x] Red test written first, by Python: the `variables` case, where the committed evaluator and engine read "`T9` has no type hint"
      while `T9` is a `TypeVar`.
- [x] Seed 8601's elements step passes.

Deferred: none
