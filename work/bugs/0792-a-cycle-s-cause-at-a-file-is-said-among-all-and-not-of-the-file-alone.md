# Bug 0792: a cycle's cause at a file is said among all, and not of the file alone

## Status

- **State:** Draft
- **Severity:** Low. The random step of CI goes red on it: twice in 107 runs of the branch that fixed
  [bug 0762](./fixed/0762-the-random-projects-of-names-make-one-python-cannot-run.md). Whether the engine's answer or the law is wrong is
  not decided.
- **Origin:** self-found · the proof of [bug 0762](./fixed/0762-the-random-projects-of-names-make-one-python-cannot-run.md)'s branch, the
  random step of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md) run 107 times: seed 412329404, project 73; and seed 705409621, project 5
- **Reported:** 2026-12-18

## Symptom

The law "one file asked alone answers as among all" (`alike_alone` in `native/conformance/record/py/random_rules.py`) is broken for
`beFreeOfCycles` over `proj/tests/b` (path `site`), at `proj/tests/b/app/db/util.py` line 2, `from .. import db`:

- among all (`resideIn("**")`): the cycle from line 2 of `app/db/util.py` through line 1 of `app/db/__init__.py` and line 2 of `app/db/db.py`, a violation;
  and a cause at the same line, "what `from .. import db` imports is not known: the package `app` sets, or may set, its own `__path__`, so
  another file may be found as `app.db` first"
- `app/db/util.py` asked alone: the violation, and no cause.

`app/__init__.py` sets its `__path__` by `setattr(sys.modules[__name__], '__path__', [HERE])`; `app/db/__init__.py` says
`from .db import X as db`, `app/db/db.py` `from .util import X`, `app/db/util.py` `from yaml import *` and `from .. import db`.

The same in seed 705409621, project 5, `beFreeOfCycles` over `proj/.gen` and `proj/src`: at line 3 of `proj/src/yaml/core.py`,
`from . import util`, among all the cycle through line 2 of `yaml/__init__.py` and line 2 of `yaml/util.py`, and the cause "`yaml` may bind that name to
something else than its module `yaml.util`"; asked alone, the cycle and no cause.

## Reproduction

```bash
python3.12 -I native/conformance/record/py/random_rules.py python3.12 --seed 412329404 --number 73 --keep <folder>
```

```bash
python3.12 -I native/conformance/record/py/random_rules.py python3.12 --seed 705409621 --number 5 --keep <folder>
```

Seven seconds each.

## Root cause

Not looked into. A cycle's cause is said once for a rule, by the module that holds the link, selected or not, at the first such
links met from each module asked about (`native/conformance/SCHEMA.md`, `eess-py-rules/1`). Among all, another module's walk meets the
link at line 2 of `util.py`; asked alone, `util.py` is on a cycle for certain, and a link on a cycle of its own leaves nothing open. Either the
engine says of a file what only the walk from another module finds, or the law asks a file alone for what it can say only among all.

Not [bug 0765](./fixed/0765-eess-py-takes-a-module-whose-own-import-fails-for-one-a-star-import-takes.md)'s fix: with it switched off
(`let bound_instead = false;` in `Cycles::ways`), both projects break the law alike.

## Fix

Not designed.

## Verification

- [ ] Red test written first
- [ ] The project above breaks no law
