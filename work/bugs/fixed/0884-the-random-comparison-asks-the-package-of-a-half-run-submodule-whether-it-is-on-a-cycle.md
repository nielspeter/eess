# Bug 0884: the random comparison asks the package of a half-run submodule whether it is on a cycle

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-comparison-laws`: which module was only partly run is taken from Python's own frames and from what
  the error is of, never from its words.
- **Severity:** Low. The law of the comparison was wrong, not the engine: it is red where engine and evaluator read what Python does. The random step of CI
  goes red on it by chance, whatever a pull request changes. And it was silent where it is to ask (below), which could have hidden a cycle not told.
- **Origin:** self-found · two random seeds beside [bug 0927](./0927-the-reason-under-one-order-of-the-roots-is-said-as-if-it-held-under-all.md)'s fix: seed 9272, project 74
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

```python
# lib/__init__.py
from . import db
# lib/db/__init__.py
from . import late
# lib/db/late.py
import lib.db
lib.db.__dict__.update(util=1)
```

`AttributeError: partially initialized module 'lib' has no attribute 'db'`. The comparison takes such an error for Python's word that there is a cycle,
and asks the evaluator for one: "Python finds `lib` only partly run, and no cycle goes through it". The cycle is there, between `lib.db` and
`lib.db.late`, and the evaluator tells it. `lib` is on none.

## Root cause

`fails_as_a_cycle` (`native/conformance/record/py/rules.py`) took the module from the words of the error, `partially initialized module '…'`. Python sets a
submodule on its package when the submodule has run, so what is not there yet is said of the package, and what is half run is the submodule.
The shape is one that the maker of random projects makes since
[bug 0850](./0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md) (`SETS`).

Two holes beside it, by the same words and the same function:

- Python 3.15 words the error another way (`module 'lib' has no attribute 'db' (consider renaming …)`), so there the law asked nothing.
- The file of the module that was half run came from `find_spec("lib.db")`, which loads `lib` again; that raised again, and the law passed over
  it. So a submodule that is half run was not asked about where its package does not load.

## Fix

The frames of the error say which modules were running, and each one's file. The module that was half run is the one a name was asked of, where it was
running; or, where that name is a submodule that was running, that submodule. No word of the error is read, so each version of Python is asked alike, and nothing
is loaded a second time.

The step prints how many modules were asked about, and for how many of them it was a submodule that its package had not got yet.

## Verification

- [x] Red first: the three files above under the law as it was say the finding above, in the words of the seed, on 3.12 to 3.15.
- [x] The step runs those files each time, before its random projects (`LETS_PASS`, `native/conformance/record/py/random_rules.py`): silent as they are read, and red
      with the evaluator broken there, the cycle not told. That second half found the hole of `find_spec`, in this fix's first version.
- [x] Each half of the law taken out is red there: the package asked and not the submodule; a submodule passed over.
- [x] Seeds 8511, 8512, 9271, 9272, 8841 and 9351, 80 projects each: 0 differ. 308 modules were asked about, 143 of them a submodule that its package had not got yet.
- [x] The imports of every recorded set run by Python 3.12 and 3.15 against the changed laws: none is read otherwise. No recorded answer is asked again, for the laws give none.

Deferred: none
