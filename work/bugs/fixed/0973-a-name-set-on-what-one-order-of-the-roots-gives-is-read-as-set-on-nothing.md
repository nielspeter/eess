# Bug 0973: a name set on what one order of the roots gives is read as set on nothing

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-bug-0853`: a name is set on each module that some order of the source roots gives, on both sides.
- **Severity:** Medium. A false green: the import takes a value that other code of the project sets, and a rule that allows only the module passes. It needs two
  source roots that hold a package of one name. CI's random step goes red on it by chance, on whatever branch it meets it.
- **Origin:** self-found · the random comparison with seed 104900957, project 5, on a branch under review. Its two forms are taken out of
  [bug 0853](../0853-a-module-handed-on-as-a-value-gains-a-name-unseen.md), which stays open for the others.
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

Two source roots, `one` and `two`, each with a package `app`; only the one in `two` has `app/core`:

```python
# one/sets.py
import app.core
app.core.db = 1

# two/uses/__init__.py
import sets
# two/uses/late.py
from app.core import db        # 1 on Python 3.12 to 3.15, where `two` comes first; there is a module two/app/core/db.py
```

`onlyImport(files("two/app/core/db.py"))` over `late.py` passed.

## Root cause

What other code sets on a module ([bug 0850](./0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md)) was asked of
what the name is under every order of the roots, and counted only where all of them gave the same module (`everywhere`, `native/crates/eess-py-native/src/names/walk.rs`;
`set_by` of the reference evaluator). Where `one` comes first there is no `app.core`, so the name counted as set on nothing, also under the order in which
Python sets it.

[Bug 0850](./0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md) had decided that on purpose, for a name that is a package under one order and an object under another, and recorded it as green. Python says
otherwise: with the roots in the order that rule gives, `from by_order import util` takes `1`, on all four versions.

## Fix

Each module that some order of the roots gives counts as set. The import is then not known: "`one/sets.py:3` sets `db` on `app.core`, so this import may
take that and not the module". Under one order alone, what the name is must still be that module and nothing else, as [bug 0850](./0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md) decided.

An answer moves only from a pass to a finding: the set of modules that a name is set on can only grow, and what is set only takes certainty away. The price is a false
alarm where the roots do come in the harmless order, and the finding does not say that an order of the roots decides it.

## Verification

- [x] Red first, through the engine: the two rules below passed, and both are findings now.
- [x] Python decides: both projects run by 3.12 to 3.15 under each order of the roots. The recorded set `identity` has the new project (`fixture/orders`) as a rule of its
      own, and the rule of [bug 0850](./0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md) has its verdict turned, with the reason.
- [x] The seed's own project, thirty files, by the comparison's law: red with the evaluator before, silent with it now.
- [x] Two sabotage rows, one for each half: the first order alone is asked, and all orders must agree. They replace the one row that held the old answer. Both seen red against the rules as Python recorded them.
- [x] Over 314 public projects (106,380 modules; each pinned to a version or a commit), one import rule and `beFreeOfCycles`, by the engine before and after: 362,630 and
      138,798 findings each time, none new and none gone. **None of them reaches what changed**, so this shows only that no project of the kind is common: of 368,693 stores on something by its
      name, 839 (in 13 projects) are read under more than one order of the roots, 9 of those (in one project) are on a module, and it is the same module under every order.

Deferred: none
