# Bug 0793: a relative import of the package running a file is read as perhaps another

## Status

- **State:** Draft
- **Severity:** Low. A cause where a violation is right: `beFreeOfCycles` says a cycle is not known that Python makes whenever the
  modules run. It fails closed, and no verdict passes that should fail.
- **Origin:** self-found · beside [bug 0792](./fixed/0792-a-cycle-s-cause-at-a-file-is-said-among-all-and-not-of-the-file-alone.md), the
  random step of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md): seed 412329404, project 73
- **Reported:** 2026-12-18

## Symptom

`beFreeOfCycles` over `proj/tests/b`, path `site`:

- `app/__init__.py` sets its `__path__` (`setattr(sys.modules[__name__], '__path__', [HERE])`)
- `app/db/__init__.py`: `from .db import X as db`
- `app/db/db.py`: `from .util import X`
- `app/db/util.py`: `from yaml import *`, then `from .. import db`

Asked of `app/db/util.py`, the cycle through `__init__.py` and `db.py` is a violation. Asked of `app/db/__init__.py` or of
`app/db/db.py`, it is a cause at line 2 of `util.py`: "what `from .. import db` imports is not known: the package `app` sets, or may
set, its own `__path__`, so another file may be found as `app.db` first".

## Reproduction

```bash
python3.12 -I native/conformance/record/py/random_rules.py python3.12 --seed 412329404 --number 73 --keep <folder>
```

Then `beFreeOfCycles` with `resideIn("tests/b/app/db/__init__.py")` over the root `proj/tests/b`.

## Root cause

Not looked into. `app.db` named from `util.py` carries `replaced` (`Modules::imported` in
`native/crates/eess-py-native/src/modules.rs`): its parent sets its path, so the link is a way to each file that would bear the name
(`Cycles::files_of`). But `util.py` runs only as a module of the package `app.db`, which is in `sys.modules` by then, and
`from .. import db` gives that package, whatever `app`'s path says. Python here: `app`'s path is a folder that does not exist, so
nothing in `app/db` runs at all; where it does run, the link is to the package that runs `util.py`.

## Fix

Not designed. Whether a relative import of a package over the importing file is that package for certain, from every walk, is a
decision about the cycles' reading.

## Verification

- [ ] Red test written first
- [ ] The project above: a violation asked of each of the three modules
