# Bug 0843: a relative import is read without the package a module sets for itself

## Status

- **State:** Fixed — 2026-12-19, on the branch `eess-py-bindings`: a relative import of a module that sets its own `__package__` is not known, in what it binds, what it imports, and what a `*` of the package takes, in the engine and the evaluator.
- **Severity:** High — a false green, rare: the pattern is deprecated (Python warns that `__package__` differs from
  `__spec__.parent`), and 3.15 still honours it.
- **Origin:** self-found · the re-check of the later commits of pull request #395 (the branch of
  [bug 0791](./0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)), 2026-12-19
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-19

## Symptom

```python
# g_past_pkg/__init__.py
__package__ = "other_pkg.inner"
from .. import util
```

```python
# other_pkg/__init__.py
util = 1
```

`g_past_pkg/util.py` exists too. Python 3.13 and 3.15 bind `g_past_pkg.util = 1`: the relative import is read from the package the
module sets for itself, `other_pkg.inner`, so `..` is `other_pkg`, and `util.py` is never loaded. The engine reads `from .. import util`
as a relative import past the top that binds nothing, so `from g_past_pkg import util` takes the submodule `util.py`, and so does the
evaluator: `onlyImport(files("src/g_past_pkg/util.py"))` asked of `takes_g_past_pkg.py` is green where Python takes `other_pkg`'s `util`.
Python's own run of the import (`ran_as_found`) reports two imports read otherwise.

## Reproduction

The fixture above, in a set in the form of `native/conformance/cases/py-rules/cycles`, with `takes_g_past_pkg.py` saying
`from g_past_pkg import util`.

## Root cause

Neither side reads an assignment to `__package__`: a relative import is resolved from the module's own name
(`Resolver::resolve_inside`, `native/crates/eess-py-native/src/resolve.rs`), and the evaluator alike.

## Fix

Where a module assigns its own `__package__` (`sets_own_package`: a symbol of the module's own, or one a function's `global` or a `:=`
sets), its relative imports are not known; the literal is not read, so a module that sets `__package__` to its own name is a cause where
Python resolves as named, a loss of precision on a deprecated pattern, not a pass. Three readings take a relative import, and each says
so, in the engine and the evaluator alike:

- **What the module binds** (`Modules::by_its_imports`, the evaluator's `bound`): such an import binds the name or not, not known.
  `from set_pkg import util` then takes one or the other, not the submodule alone.
- **What the import itself imports** (`Modules::named_things`): not placed, a cause, "this module sets its own `__package__`, from which
  Python reads its relative imports; import by the module's full name". It was a cause before, "it goes past the top-level package", by
  the wrong reason.
- **What a `*` of the package takes** (`imported_of_its_own`, the evaluator's `starred`): any module of it may be imported, as for an
  `__init__` that runs a module of the project.

The random generator makes the shape: `INITS` (`native/conformance/record/py/random_rules.py`) holds `__package__ = '{t}.inner'` with
`from .. import {m}`. With this record's reading taken out of the evaluator, Python's run of the imports stops it on 4 of 3,200 projects
of seeds 8440 to 8479, among them seed 8450 project 68 (`from space import db`) and seed 8470 project 70 (`from app import *`, which
showed the third reading); on the fix both differ in nothing.

## Verification

- [x] Red test written first, by Python: the set `cycles` (`known/src/set_pkg`, `other_pkg`, `set_star` and their importers) stopped the
      evaluator as it was, four imports read otherwise than Python ran them. Recorded on 3.12 to 3.15 with the fix: three rules, each by
      hand, no other answer of any set changed (`rule_cases`).
- [x] The random generator makes the shape above, and the step's oracle sees it: seed 8450 project 68, seed 8470 project 70.
- [x] Sabotage rows "binds: a relative import binds as the module is named, whatever package it sets for itself", "modules: a relative
      import is read as the module is named, whatever package it sets for itself" and "binds: what a `*` takes of an `__init__` that sets its
      own package is read as it is named".

- [x] The random step's oracle takes this record's reading as a cause: `ran_as_found` excuses an unplaced import whose why is "this module sets its own `__package__`", which Python runs (seeds 8502 to 8505, the re-check of pull request #401).

Deferred: none
