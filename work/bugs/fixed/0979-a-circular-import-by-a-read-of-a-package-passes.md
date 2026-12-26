# Bug 0979: a circular import by a read of a package passes

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-bug-0979`: a read of a name through an import counts as an import of what it reads, on both sides.
- **Severity:** High. A false pass: `be_free_of_cycles()` is green over code that Python refuses to import, and Python's own words name a circular import. The random step of CI is red on
  one arm of it in about one run in eight, whatever a pull request changes; that is the law doing its work.
- **Origin:** self-found · the random step of CI on #441, seed 657893251, project 50
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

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
[bug 0850](./0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md) (`SETS`, `native/conformance/record/py/random_rules.py`): of 50 runs of the step, 80 projects each, 6 are red on it.

## Fix

A read of a name through an import counts as an import of what it reads, made where the read stands (`native/crates/eess-py-native/src/cycles/reads.rs`; `through_imports` in the evaluator):

- `lib.db.db` asks `lib` for `db`, which is there once `lib.db` has run to its end, and `lib.db` for its `db`. `pkg.X` asks `pkg`.
- What a statement has loaded that always ran before the read adds nothing: `import pkg.sub`, and `pkg.sub` read, asks nothing of `pkg`. A package over the module that reads is never loaded by then, for it is running.
- "Always ran before the read": it stands above the read, in the same block or in one around that, or in the body of the `try` whose `else` the read is in, for Python runs that only once the body has run to
  its end. One below, in another function, in the other arm of an `if`, or in an `if`, a `try` or a `with` that ends above the read may have loaded nothing by then, and Python refuses each of those where it has not. The import that gives the read its name counts wherever it stands, for the read is of that only once it has run. The facts of an import say from where to where it has been made (`Import::made`).
- A read in a function counts whether or not anything calls it while the module loads, as an import there does, and `ignoring="deferred-imports"` leaves out both. Where nothing does, that is a finding where Python loads.
  The import beside it may be none: `import lib.db.db` in a function of `lib/db/core.py` asks nothing of `lib`, and the read of `lib.db.db` there does. That is decided and not left over: the narrow form below passes what Python refuses.
- A read is no surer than the import it starts from. Where that is not known, the cause is the import's own, at its line, and is said once.

Two forms were measured over the corpus before one was chosen. Reads made while the module loads alone would have been the narrow one: it misses the read in a function that is called while the module loads, which Python refuses.

Left as it was:

- A read below a `try` that ends only with the import made: one with a `finally` and no handler, or whose handlers all raise. It is found, and Python 3.12 to 3.15 load it.
- A package that reads itself through its parent ([bug 0980](../rejected/0980-a-package-that-reads-itself-through-its-parent-passes.md)).
- The packages said to bind their own modules otherwise when they do not ([bug 0992](./0992-a-package-that-touches-builtins-is-said-to-bind-its-own-modules-otherwise.md)), which give most of the new causes.
- A statement in a function of a package that takes the package's own module before the package binds the name itself ([bug 0993](../rejected/0993-a-function-of-a-package-that-imports-the-package-s-own-module-before-its-name-is-bound-passes.md)).

## Measured

Over 314 public projects (each pinned to a version or a commit), by the engine before and after, in one run side by side:

|                                           | every import       | `ignoring="deferred-imports"` |
| ----------------------------------------- | ------------------ | ----------------------------- |
| causes of the rule before                 | 30,442             | 24,637                        |
| new causes                                | 665 in 38 projects | 169 in 14 projects            |
| of them told once for a file and a reason | 581 in 27          | 159 in 13                     |
| findings of a cycle before                | 108,363            | 17,719                        |
| new findings                              | 273 in 24 projects | 16 in 2 projects              |
| answers gone                              | 0                  | 0                             |
| projects green before                     | 69 of 314          | 94 of 314                     |
| of them red now                           | 0                  | 0                             |

605 of the 665 new causes are of one reason, that a package may bind the name to something else than its module: thirty of them by lot are in [bug 0992](./0992-a-package-that-touches-builtins-is-said-to-bind-its-own-modules-otherwise.md).
251 of the files with a new cause or finding had none before.

257 of the 273 new findings are left out by `ignoring="deferred-imports"`: what they rest on is written in a function. The other sixteen are in `networkx` and `eventlet`, each in a file whose import statement was found on a cycle
before. They are true: in a small copy of `networkx`'s shape a module that `__init__` imports early loads what the later ones read of the package, so Python loads all of it, and in the other order 3.12 to 3.15 raise.

The counts are those of the engine as the review of #449 left it: that a read in an `else` goes by the body of its `try` changed none of them.

What a statement has loaded by then was read in three ways before it was right, and each was counted:

| What counts as loaded                                                                     | new causes | new findings | with `ignoring` |
| ----------------------------------------------------------------------------------------- | ---------: | -----------: | --------------- |
| nothing, each package on the way is asked                                                 |      1,467 |          566 | 179 and 23      |
| what any statement loads, but for one in a function where the read is made at the top     |        664 |          284 | 169 and 23      |
| what a statement loads that always ran before the read, or that gives it its name (built) |        665 |          273 | 169 and 16      |

The second passes what Python refuses (a read above the statement, or in the other arm of an `if`), and finds a cycle where a name that `from pkg import name` has bound is read, which asks `pkg` nothing. Of 14,489 reads of the kind over the
corpus, 14,391 stand below a statement that always ran. The first finds 316 more in the one project that has the shape of [bug 0993](../rejected/0993-a-function-of-a-package-that-imports-the-package-s-own-module-before-its-name-is-bound-passes.md),
by its reads and not by the statement at fault.

## Verification

- [x] Red first, through the engine: each row of the table that is green and raises is a recorded rule of `cycles` (`fixture/reads`), and a finding now. Python 3.12 to 3.15 decided each.
- [x] Green still: `import lib.db.db` with no read, and `pkg.sub` read through `import pkg.sub`.
- [x] A read in a function is a finding, and none with `ignoring="deferred-imports"`, as an import made there.
- [x] Seed 657893251, project 50, is silent under the law as it is: red with the evaluator before.
- [x] The law that a cycle goes by what `notImport` finds (`native/crates/eess-py-native/tests/rule_laws.rs`) follows a read by the rule's sentence, worked out from the facts and not from the engine's reading,
      but for where a statement has always run (`Import::made`): that is the engine's own word in the law too, so the law does not guard it. The evaluator works it out from CPython's tree, and the recorded rules hold both to Python.
- [x] The review of #449 found a false red: a read in the `else` of a `try` whose body imports what it reads. Red first, as a recorded rule; green now. Two beside it stay red, as Python refuses them: the import under an `if` of the body, and
      the read in a handler.
- [x] 50 rows of the sabotage matrix, "reads: …", each seen red against the recorded rules. Three were green at first and got the case that catches them.

Deferred: none
