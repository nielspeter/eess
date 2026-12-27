# Bug 0765: eess-py takes a module whose own import fails for one that a star import takes

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-flakes`: a module that a `*` import takes by its name, where the package may bind that name to something else, is one of the two in what the import depends on, as it is of `from pkg import db`.
- **Severity:** Low — a finding said for certain of a module that Python does not give the importer. It takes a package that
  imports its own module under `try`, with a fallback, and a module that cannot load. The finding can be waived.
- **Origin:** self-found · the random projects of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 93,
  seed 93001, project 339, on the code from before that task; and seeds 180102, project 240, and 240101, project 261, after it
- **Reported:** 2026-12-17 · **Fixed:** 2026-12-18

## Symptom

`app/pkg/__init__.py`:

```python
try:
    from . import db
except ImportError:
    db = None
```

`app/pkg/db.py` says `import not_installed`, and `app/user.py` says `from .pkg import *`. In Python `app.user.db` is `None`, and
`app.pkg.db` is not among the loaded modules. `notImport(files("app/pkg/db.py"))`, asked of `app/user.py`, is a finding for
certain, where a cause is right: the `*` may take the module or what the package binds in its place.

## Reproduction

```bash
python3.12 native/conformance/record/py/random_rules.py python3.12 --projects 400 --rules 6 --seed 93001 --number 339
```

On the code of 2026-12-18 the first seed differs in nothing; `--seed 180102 --number 240` still does: Python takes
`tests/b/app/__init__.py` alone for `from app import *`, and the evaluator reads it to depend on `app/util.py` too, for certain.

## Root cause

What a `*` import of a package with no `__all__` takes is every module of it that its `__init__` imports
(`imported_of_its_own` in `native/crates/eess-py-native/src/bindings.rs`), and with one, each module it lists. Each is read by
`named_from`, as `from pkg import db` is, so where the package may bind the name to something else it is `Takes::Either`. But only
`from pkg import db` was read as one of the two (`Named::takes_either` in `src/modules.rs`, and `either` in `Cycles.one` of
`native/conformance/record/py/rules.py`): of a `*`, the module was a way for certain. The reference evaluator read it alike, so the two
agreed, and Python's run of the import (`ran_as_found`) was what said otherwise.

Which verdict that changes. `notImport` and `onlyImport` judge what an import names, and a `*` names the module as
`from pkg import db` does, whatever it takes in the end (`native/conformance/SCHEMA.md`, `eess-py-rules/1`): the finding of the record's
symptom is the one `from .pkg import db` gets, and stays. What the import depends on decides `beFreeOfCycles`: where the package
lists the module in `__all__` and binds its name only under a condition, so that its `__init__` does not import it, a cycle through
the module was a finding for certain where a cause is right. Where the `__init__` imports the module, as in the symptom, the cycle
goes through the `__init__` either way and the verdict is the same; Python's run of the import is what goes red.

## Fix

The engine's way, applied to a `*`: `Named::star_takes_either` gives the package and the module where a `*` takes the module by its
name and the package may bind it otherwise (`Takes::Either`); `Cycles::ways` reads that module as one way or none, as it reads a
module that an installed copy may stand for (`may_be_none`), and says why by the words `from pkg import db` is said in
(`Cycles::why`). The evaluator alike (`bound_instead` in `Cycles.one`). The package's `__init__` stays a way for certain: Python runs it
whatever the `*` takes. Nothing new is named.

## Verification

- [x] Red test written first, by Python: the set `cycles` (`fixture/known/src/listing`, `tried` and `takes_tried.py`) recorded by the
      evaluator as it was stops, Python taking `__init__.py` alone of each `*` that it read to depend on the module for certain. Recorded
      by the fixed evaluator on 3.12 to 3.15: two rules added, "all of a package that may bind a module it lists" (a cause) and "all of a
      package whose own import of its module may fail, that module forbidden" (a violation), no other answer changed. Before the fix the
      engine said the first a violation for certain, `listing/run.py:1` → `listing/db.py:1`.
- [x] Sabotage row "cycles: a module a `*` takes is taken for certain, whatever the package binds by its name" goes red.
- [x] The random project above differs in nothing, and so do `--seed 180102 --number 240` and `--seed 240101 --number 261`

Deferred: none
