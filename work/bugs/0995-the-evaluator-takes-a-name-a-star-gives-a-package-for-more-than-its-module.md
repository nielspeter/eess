# Bug 0995: the reference evaluator lets a name that a `*` gives a package hide the package's module

## Status

- **State:** Draft. Reproduced and shrunk, not designed.
- **Severity:** Low. The defect is the reference evaluator's (`native/conformance/record/py`), which no adopter runs: eess-py's answer is the right one by Python in each shape below. Its cost is a red random step
  over a seed that draws the shape, which is no longer any run's by chance since continuous integration runs one written seed.
- **Origin:** self-found · the random rules of eess-py's continuous integration, seed 769420366, project 0, on the pull request that brings the three bugs named below, #449
- **Reported:** 2026-12-25

## Symptom

```python
# app/__init__.py
from .given import *
# app/given.py
db = 1
# app/db/util.py
import app.db
app.db.core = 1
# app/db/late.py                 (app/db/core.py is there)
from app.db import core
```

Of `late.py`, a rule that allows neither says by the engine that the import takes `app.db`, for line 2 of `app/db/util.py` sets `core` on it, and by the evaluator that it takes the module `app.db.core`. Python 3.12 gives `1` once
`app.db.util` is loaded, as the engine says.

| the package `app`, and how `core` is set               | engine | evaluator  | Python 3.12 |
| ------------------------------------------------------ | ------ | ---------- | ----------- |
| a `*` gives it `db`, and `app.db.core = 1`             | is set | the module | `1`         |
| the same, and `vars(app.db).setdefault("core", 1)`     | is set | the module | `1`         |
| the same, and `from app import db`, then `db.core = 1` | is set | the module | `1`         |
| the same, with `app/db/__init__.py` there              | is set | the module | `1`         |
| `db = 1` in `app/__init__.py` itself                   | is set | is set     | `1`         |
| nothing gives `app` a `db`                             | is set | is set     | `1`         |

The roots do not matter: one root, two, three, or the root on the interpreter's path as well give the same. The project of the seed has three, by a link.

## Root cause

`import app.db` binds `db` on `app` after `app/__init__.py` has run, whatever that bound before. The evaluator's `module` (`native/conformance/record/py/names.py`) reads a name that a `*` gives as another thing that `app.db` may be, and an
assignment in the `__init__` itself not so. Then `app.db` is no module for certain, and what is set on it is passed over. This was read in the code and not proven by a change.

It was there before [bug 0854](./fixed/0854-a-name-a-star-gives-only-where-a-package-s-own-module-is-there-is-read-as-given.md), [bug 0973](./fixed/0973-a-name-set-on-what-one-order-of-the-roots-gives-is-read-as-set-on-nothing.md) and
[bug 0979](./fixed/0979-a-circular-import-by-a-read-of-a-package-passes.md): the engine and the evaluator of `eess-py` at 9fa231bd answer these shapes the same way.

## Verification

- [ ] Red first: the first row of the table as a recorded rule of `identity`, where the engine and the evaluator differ today.
- [ ] Python decides each row, on 3.12 to 3.15.
- [ ] Project 0 of seed 769420366 is silent (`random_rules.py python3 --projects 80 --rules 6 --seed 769420366 --number 0`).
