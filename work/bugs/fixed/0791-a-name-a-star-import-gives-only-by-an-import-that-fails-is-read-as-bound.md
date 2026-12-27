# Bug 0791: a name a star import gives only by an import that fails is read as bound

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-flakes`: an import of what no finder finds raises, and binds nothing, as `from . import x` with no `x` already did.
- **Severity:** Low. The random step of CI goes red on it: once in 107 runs of the branch that fixed
  [bug 0762](./0762-the-random-projects-of-names-make-one-python-cannot-run.md). The reference evaluator reads an import that Python
  cannot run as one that takes what a package binds, and the engine alike: `onlyImport` passed an import that raises.
- **Origin:** self-found · the proof of [bug 0762](./0762-the-random-projects-of-names-make-one-python-cannot-run.md)'s branch, the
  random step of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) run 107 times: seed 360709215, project 65
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-18

## Symptom

Under every order of the roots, Python's run of the import (`ran_as_found` in `native/conformance/record/py/rules.py`) says:
line 3 of `proj/tests/a/yaml/db.py`, `from . import util`: "Python raises ImportError, and it is read as" the package `yaml` alone, no
submodule and nothing that is not known.

- `proj/tests/a/yaml/__init__.py`: `from lib import *`
- `proj/lib/__init__.py`: `extend_path` on its `__path__`, then `try: from gone import util` / `except ImportError: pass`; no `__all__`
- `yaml` holds no module `util` (a `util.pyi` alone), and no root holds `gone`.

So `yaml` binds `util` only where `lib`'s import of `gone` runs, which it never does here, and Python raises.

## Reproduction

```bash
python3.12 -I native/conformance/record/py/random_rules.py python3.12 --seed 360709215 --number 65 --keep <folder>
```

Six seconds. The code of [bug 0765](./0765-eess-py-takes-a-module-whose-own-import-fails-for-one-a-star-import-takes.md)'s fix
does not touch it: that changed what a `*` import depends on in a cycle, and this is what `from . import util` names.

## Root cause

Whether a module binds a name (`Modules::start` in `native/crates/eess-py-native/src/bindings.rs`, `bound` in the evaluator) read every
import that binds the name as binding it. An import of a module that no finder finds raises `ImportError` instead, and binds nothing:
under `try` the module goes on without the name, and without `try` it does not load. The `*` is not needed: `from gives import util`, where
`gives` binds `util` only by `from gone import util` under `try`, is read alike.

## Fix

The engine's own shape, applied: `start` already read "`from . import x`, where there is no `x`: it raises, and binds nothing" (`broken`).
An import whose module resolves to `Found::NotFound` is read the same way, and the evaluator alike (`answer["found"] == "not-found"`). A
module found that lacks the name (`from os import nothere`) is not this record's: it is read as before. Nothing new is named.

`onlyImport(files("src/gives/__init__.py"))` asked of `from gives import util` was green: the import was read as taking what `gives`
binds. It is a cause now, "`gives` is `…/gives/__init__.py`, which binds no `util` that can be read and holds no module of that name".

### Found after: a module a finder may find (CI's random step, seed 725911517, project 49)

The evaluator's half of the fix read every import its oracle calls `not-found` as binding nothing; the engine's, only one whose
resolution is `Found::NotFound`. Where a package over the module sets its own path (`site/yaml/__init__.py` calls `extend_path`), the
engine declines the module (`Decline::AssignsPath`) and read the import as binding for certain, as before the fix, and the evaluator read
it as binding nothing. In project 49 `rooted/libs/space/core.py` binds `util` only by `from yaml.util.util import util`, and
`from space.core import util` (line 11 of `rooted/libs/lib/uses.py`) was a cause by the evaluator and nothing by the engine.

Python: a package of the form, `declining/__init__.py` binding `util` only by `from widened.nothere import util` under `try`, where
`widened` extends its path, raises `ImportError` on `from declining import util`, and the engine took it for `declining`'s binding:
`onlyImport` of `declining/__init__.py` was green. That is this record's false green, of a module a finder may find. Neither "binds"
nor "binds nothing" is known there: the import binds the name, or raises.

Both now read it so where the decline is one the evaluator mirrors: a binding by an import of a module the resolver declines is not
known (`Binds::Unknown`, the evaluator's `UNKNOWN`, by `why_declined`), unless the module binds the name otherwise for certain.
`why_declined` names four of the engine's declines that an import can meet: `__main__`, a package that sets its own path, an
environment's own finder and a `.pth` line. It has no clause for a zip archive on the path (`Decline::ZipPathEntry`), where the two
still read it otherwise ([bug 0844](./0844-the-evaluator-reads-two-declined-shapes-otherwise-than-the-engine.md)). A package's name is then a cause, "whether
`declining` binds `util` is not read"; a plain module's, as before for a name it may not bind, only where another file bears the name, so
project 49's line 11 is nothing on both sides. That is a pass where the verdict does turn on it: the same plain module binding the
name by an import no finder finds is red ([bug 0841](./0841-a-plain-module-s-name-not-known-passes-where-one-not-bound-is-red.md)). The case "a name a package binds only by an import that a
package's own path may serve, its init alone allowed" (the set `cycles`, `known/src/widened`, `declining` and `takes_declining.py`), red
on the engine as it was and recorded on 3.12 to 3.15 with no other answer changed; the sabotage row "binds: an import of what a finder
may find binds for certain".

The evaluator's half then asked whether a module is declined of an import that names none: a relative import past the top-level
package, whose answer is `not-found` with no module. It stopped with an `AttributeError` (CI's random step, seed 434037454, projects 12,
16 and 32). Python raises `ImportError` on such an import, unless the module sets `__package__`, which neither side reads
([bug 0843](./0843-a-relative-import-is-read-without-the-package-a-module-sets-for-itself.md)); the engine's resolver gives it
`Found::NotFound`, so both read it as binding nothing; the evaluator does so now. The case "a name a package binds only by a relative import past the top, its init alone
allowed" (the set `cycles`, `known/src/beyond`, `takes_beyond.py`) stopped the evaluator as it was, and is recorded on 3.12 to 3.15, a
cause, with no other answer changed.

## Verification

- [x] Red test written first, by Python: the files now in the set `identity` (`fixture/star/src/gives`, `failing` and their importers),
      recorded alone in a set of their own, stop the evaluator as it was on both imports ("Python raises ImportError, and it is read as" the
      package); the engine said `onlyImport` green. Two rules added to `identity`, each a cause by hand.
- [x] The project above differs in nothing.
- [x] Project 49 of seed 725911517 differs in nothing, and the case above is red on the engine as it was.
- [x] Projects 12, 16 and 32 of seed 434037454 run and differ in nothing (0 of 18 rules).

Deferred: none
