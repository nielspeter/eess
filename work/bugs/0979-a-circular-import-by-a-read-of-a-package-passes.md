# Bug 0979: a circular import by a read of a package passes

## Status

- **State:** Draft
- **Severity:** High. A false pass: `be_free_of_cycles()` is green over code that Python refuses to import, and Python's own words name a circular import. The random step of CI is red on
  one arm of it in about one run in eight, whatever a pull request changes; that is the law doing its work.
- **Origin:** self-found · the random step of CI on #441, seed 657893251, project 50
- **Reported:** 2026-12-23

## Symptom

```python
# lib/__init__.py: empty
# lib/db/__init__.py
from . import core
# lib/db/core.py
import lib.db.db
kept = lib.db.db
# lib/db/db.py
X = 1
```

`modules(project()).should().be_free_of_cycles()` is green, with `ignoring="deferred-imports"` too. Python 3.12 to 3.15 refuse `import lib.db`: `AttributeError: cannot access submodule
'db' of module 'lib' (most likely due to a circular import)`.

It is one arm of several. Each row is a project of a few files, asked of the rule through `.check()` and of Python 3.12 and 3.15, each module imported first in a process of its own:

| what the module that closes the cycle does while it loads                              | Python                    | the rule  |
| -------------------------------------------------------------------------------------- | ------------------------- | --------- |
| `import lib.db.db` in `lib/db/core.py`, and no read                                    | loads                     | green     |
| the same, and reads `lib.db.db`                                                        | raises, whatever is first | **green** |
| the same, and reads `lib.db.X`, which `lib/db/__init__.py` sets before it loads `core` | raises, whatever is first | **green** |
| `import lib` there, and reads `lib.db.db`                                              | raises, whatever is first | **green** |
| `import pkg.sub` in `pkg/core.py`, and reads `pkg.sub`                                 | loads                     | green     |
| the same, and reads `pkg.X`, which `pkg/__init__.py` sets after it loads `core`        | raises, whatever is first | **green** |
| the same, and reads `pkg.other`, which `pkg/__init__.py` loads after `core`            | raises, whatever is first | **green** |
| `import a.b` or `import a` in `m.py`, and reads `a.c`; `a/c.py` imports `m`            | raises, whatever is first | **green** |
| `from a import b` in `m.py`, and reads `b.c`; `a/b/c.py` imports `m`                   | raises, whatever is first | **green** |
| the second row's read in a function that nothing calls while the module loads          | loads                     | green     |
| the same function, called while the module loads                                       | raises, whatever is first | **green** |
| `import pkg` in `pkg/core.py`, and reads `pkg.X`                                       | by the order in `pkg`     | the cycle |

## Root cause

A cycle goes by what each import statement loads (`Named::loads`, `native/crates/eess-py-native/src/modules.rs`; `run_on_the_way` in the evaluator, `native/conformance/record/py/rules.py`): the
module it names, and each package Python runs on the way, but for one that is the importing module or over it, which is running already. That is right of the statement.

A statement binds a name, and what the module then reads through that name can depend on more than the statement loads: on its own package, which is not ready before its `__init__` has run to the
end, or on a module that another statement elsewhere is to load. `from lib import db` and `from pkg import X` say the same by a statement, and are counted. The read is not.

An annotation is such a read where Python evaluates it as the function is defined: on 3.12 and 3.13, without `from __future__ import annotations`.

The law that found it (`fails_as_a_cycle`, `native/conformance/record/py/rules.py`) takes Python's own error for its word that there is a cycle. The projects have the first arm since
[bug 0850](./fixed/0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md) (`SETS`, `native/conformance/record/py/random_rules.py`): of 50 runs of the step, 80 projects each, 6 are red on it.

## Verification

- [ ] Red first, through `.check()`: each row of the table that is green and raises.
- [ ] Green still: `import lib.db.db` with no read, and `pkg.sub` read through `import pkg.sub`.
- [ ] A read in a function is a finding, and none with `ignoring="deferred-imports"`, as an import made there.
- [ ] Seed 657893251, project 50, is silent under the law as it is.
