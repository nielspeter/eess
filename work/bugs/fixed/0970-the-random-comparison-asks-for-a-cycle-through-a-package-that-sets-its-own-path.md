# Bug 0970: the random comparison asks for a cycle through a package that sets its own path

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-run-names`: what an import takes through such a package counts as not known, as the comparison's
  law of the imports has it.
- **Severity:** Low. The law of the comparison was wrong, not the engine: the rule tells a cause at that import, so nothing passes. The random step of CI
  goes red on it by chance, whatever a pull request changes.
- **Origin:** self-found · random seed 915, project 0, beside [bug 0915](./0915-a-name-that-one-run-alone-has-reds-its-rule-both-ways.md)'s review
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

```python
# lib.py
import pkg.db
# pkg/__init__.py
__path__ = [__path__[0] + '/core']
# pkg/db.py: empty
# pkg/core/db.py
from lib import missing
```

`import lib` raises `ImportError`, for `lib` is only partly run when `pkg/core/db.py` asks it for a name. The comparison takes that for Python's word that
there is a cycle, and asks the evaluator for one: "Python finds `lib` only partly run, and no cycle goes through it".

The evaluator reads `import pkg.db` as `pkg/db.py`, and says beside it that another file may be found first, for `pkg` sets its own `__path__`. eess-py says
the same: `be_free_of_cycles` is red at that import with "what `import pkg.db` imports is not known".

## Root cause

`fails_as_a_cycle` (`native/conformance/record/py/rules.py`) asks for no cycle where an import may be any module. It did not count an import that a package
with a `__path__` of its own may turn to another file. The law of the imports in the same file (`ran_as_found`) does count it.

## Fix

The law of the cycles counts it by the same words.

## Verification

- [x] Red first: the four files above under the law as it was say the finding above, on 3.12.
- [x] The step runs those files each time, before its random projects (`LETS_PASS`, `native/conformance/record/py/random_rules.py`): silent as they are read,
      on 3.12 and 3.15, and red with the evaluator broken there, what `pkg` does with its path not told.
- [x] Seed 915, project 0: 2 imports read otherwise under the law as it was, none now.

Deferred: none
