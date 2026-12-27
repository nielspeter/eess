# Bug 0935: the random comparison is red where only a `__getattr__` may give a name beside a `*`

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-comparison-laws`: the comparison asks what the module binds as the reading itself was asked, and Python
  whether it asked the module's `__getattr__`.
- **Severity:** Low. The law of the comparison was wrong, not the engine. The random step of CI goes red on it by chance, whatever a pull request changes.
- **Origin:** self-found · two random seeds beside [bug 0927](./0927-the-reason-under-one-order-of-the-roots-is-said-as-if-it-held-under-all.md)'s fix: seed 9272, project 41
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

```python
# pkg/util.py
def __getattr__(name: str) -> object:
    raise AttributeError(name)
from .db import *
# pkg/db.py
from typing import TYPE_CHECKING
if TYPE_CHECKING:
    from .util import X
```

`from .util import X` raises `ImportError`, and is read as `pkg.util`: what only a module's `__getattr__` may give is a limit that
[plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) states, and the comparison lets it pass. Here it was red all the same.

## Root cause

`ran_as_found` (`native/conformance/record/py/rules.py`) asked anew whether the module binds the name, and asked another question than the reading had. The reading
asks what is bound while `pkg/db.py` runs, at that line: nothing by the `*`, so only the `__getattr__` may give it. The comparison asked what is bound when all has run:
the `*` gives it then, from this very import. So the reading said "served", the comparison heard "yes", and an `ImportError` was not let pass.

The evaluator and the engine from before [bug 0850](./0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md) read it alike, so it is older than that.

## Fix

The comparison asks with what is running, as the reading did, and lets the error pass only where two things hold: the reading said that only a `__getattr__` may give the name;
and Python, as it ran, found the module without the name and with a `__getattr__` of its own. The second is new, so the law lets less pass than before: of a
module that has no `__getattr__`, nothing.

The step prints how many names were let pass so.

## Verification

- [x] Red first: the two files above under the law as it was say the finding of the seed, on 3.12 to 3.15.
- [x] The step runs those files each time, before its random projects (`LETS_PASS`, `native/conformance/record/py/random_rules.py`): silent as they are read, and red
      with the evaluator broken there: `util` has no `__getattr__`, nothing gives the name, and the evaluator says that a `__getattr__` may.
- [x] Each half of the law taken out is red there: another question than the reading's; Python not asked; every `ImportError` of a plain module let pass.
- [x] Seeds 8511, 8512, 9271, 9272, 8841 and 9351, 80 projects each: 0 differ. 18 names were let pass so.
- [x] The imports of every recorded set run by Python 3.12 and 3.15 against the changed laws: none is read otherwise.

Deferred: none
