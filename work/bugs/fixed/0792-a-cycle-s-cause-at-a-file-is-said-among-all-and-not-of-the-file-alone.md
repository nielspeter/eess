# Bug 0792: a cycle's cause at a file is said among all, and not of the file alone

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-flakes`: the law asked too much; of `beFreeOfCycles` it asks now that what all modules say of a file is what the file says alone and what every other module says of it.
- **Severity:** Low. The random step of CI goes red on it: twice in 107 runs of the branch that fixed
  [bug 0762](./0762-the-random-projects-of-names-make-one-python-cannot-run.md). The engine's answers are right; the law of the random comparison asked a file
  alone for what only another module's question says.
- **Origin:** self-found · the proof of [bug 0762](./0762-the-random-projects-of-names-make-one-python-cannot-run.md)'s branch, the
  random step of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) run 107 times: seed 412329404, project 73; and seed 705409621, project 5
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-18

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

A cycle's cause is said once for a rule, by the module that holds the link, selected or not, at the first such
links met from each module asked about (`native/conformance/SCHEMA.md`, `eess-py-rules/1`). Asked alone, each of `app/db/__init__.py`
and `app/db/db.py` says the cause at line 2 of `util.py`, and `util.py` alone says its violation: whichever way its link is read, it leads
back to `util.py`, and not each way back to the other two. In the second project, `yaml/__init__.py` binds `util` under `try` with a
fallback, so `from . import util` in `core.py` takes the module or that binding; either way `core.py` is on a cycle, and which way is
taken decides whether `__init__.py` and `util.py` are. That is what Python does: the answer of each module's question is right.

So the engine is right, and the law asked too much. The crate's own law, "modules judged one at a time answer as together"
(`tests/rule_laws.rs`), compares the union of every module asked alone with all of them together; in both projects the cause is in
that union, said by `__init__.py` asked alone (and by `db.py`, or by `util.py`).
`alike_alone` in `native/conformance/record/py/random_rules.py` asks a few files alone, and compared what is said at the one file:
a cause another module's question says there is not that file's to say.

The first project shows an imprecision beside it, recorded as
[bug 0793](../0793-a-relative-import-of-the-package-running-a-file-is-read-as-perhaps-another.md): from the walks of `__init__.py`
and `db.py`, the link at line 2 of `util.py` is read as perhaps another file, where Python gives the package running `util.py`.
A cause where a violation is right, not a pass.

Not [bug 0765](./0765-eess-py-takes-a-module-whose-own-import-fails-for-one-a-star-import-takes.md)'s fix: with it switched off
(`let bound_instead = false;` in `Cycles::ways`), both projects break the law alike.

## Fix

`alike_alone` asks the crate's law exactly, in two requests rather than one for each module: of `beFreeOfCycles`, each file asked alone
is asked a second time with every other module (`doNotResideIn` the file), and what all modules say of the file must be what those two
say of it, by its words too. One more request for each file asked alone under a cycles condition; the engine is unchanged.

A first form of the fix allowed among all, at a line where the file alone says its violation, any cause more. The review of the pull
request showed it wider than the case: a fault planted in `Cycles::judge` (from its second call on a graph, a cause beside each
violation) went red under the law as it was and passed that form. Under this one it is red, 6 lines on project 73. By places alone (file,
line, kind) the planted cause and the true one are one, so the law compares what each finding says.

Seed 777, project 41, red on an older base as well, is this record's case: among all, a violation and the cause "`lib` may bind that
name to something else" at line 4 of `tests/b/lib/db.py`; the file alone, the violation; every other module, the cause.

The engine's answer for this shape is recorded already in the set `cycles`: "a name the package may bind, each way leading back"
(the violation at `both/run.py`) and "a module that leads to a name the package may bind" (the cause that `db.py`'s question says at
`run.py`), held by the sabotage row "cycles: a link on a cycle of its own leaves nothing open".

## Verification

- [x] Red test written first: both projects broke the law as it was, as the record says.
- [x] The projects above break no law (`--number 73` of seed 412329404, `--number 5` of seed 705409621, and `--number 41` of seed 777:
      0 of 6 rules differ); the crate's laws hold; 80 projects of seed 590020369, 0 differ.
- [x] The planted extra cause above is red under the law.

Deferred: [bug 0793](../0793-a-relative-import-of-the-package-running-a-file-is-read-as-perhaps-another.md), the imprecision
beside it.
