# Bug 0841: a plain module's name not known passes where one not bound is red

## Status

- **State:** Fixed — 2026-12-19, on the branch `eess-py-bindings`: of a plain module whose source is read, a name not known is a cause whether another file bears it or not, in the engine and the evaluator; the step's own run of the imports no longer excuses it.
- **Severity:** High — a false green. Of a module that is no package, a name whose binding is not known passes `onlyImport` unless
  another file bears the name, where the same name not bound is a cause: the verdict turns on the binding, and [ADR-021](../../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) makes a reading
  the verdict depends on a cause.
- **Origin:** self-found · the re-check of the later commits of pull request #395 (the branch of
  [bug 0791](./0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)), 2026-12-19
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-19

## Symptom

Two plain modules of a root `known/src`, each imported as `from <module> import util` by `known/src/takes_<module>.py`, under
`onlyImport(files("src/<module>.py"))`:

```python
# h_mod.py: the module is not found, so the binding is No
try:
    from . import util
except ImportError:
    pass
```

```python
# j_mod.py: the module is declined (widened calls extend_path), so the binding is Unknown
try:
    from widened.nothere import util
except ImportError:
    pass
```

Python raises `ImportError` on both imports. `h_mod` is a cause on both sides ("binds no `util`"); `j_mod` is green on both. The same
filter passes a plain module whose binding is `Unknown` for an unread `*` import or a `__getattr__` that lists nothing. Before [bug 0791](./0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)'s
reading of a declined import, `j_mod` was `Yes`, green too.

## Reproduction

The fixture above, in a set in the form of `native/conformance/cases/py-rules/cycles` (with `widened/__init__.py` calling
`extend_path`); the engine's answer by the seam's `judge` example, the evaluator's by `rules.judge`.

## Root cause

For a module that is no package, `Modules::named_things` (`native/crates/eess-py-native/src/modules.rs`,
the arm "A module that is no package holds no other") turns `Binds::Unknown` into a thing only where a rival file bears the name
(`rivalled`); else it names nothing more, and the import passes. The evaluator reads it alike (`held == UNKNOWN and rivals`).

## Fix

Of a module that is no package and whose source is read, a binding that is not known (`Binds::Unknown`, the evaluator's `UNKNOWN`) names
a perhaps whether a rival file bears the name or not: "whether `m` binds `x` is not read". `onlyImport` is then a cause, as for a name
not bound. The arm of `named_things` (`native/crates/eess-py-native/src/modules.rs`) and the evaluator's branch of `named_things`
(`native/conformance/record/py/rules.py`) alike. Two readings keep the filter on a rival file, each a decided verdict of the set
`identity`: what only a `__getattr__` may give (`Served`, the limit the plan states for a package, "a name a plain module may bind, and a
file of the project bears"), and what a module whose source is not read binds ("what is compiled is not read for what it binds"). With
[bug 0840](./0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md), a plain module's name
bound only under a condition is such an `Unknown`, so it is a cause too.

What the consumers do: `onlyImport` asks the perhaps, a cause; `notImport` with a `files()` target is a cause where the perhaps may be
the project's (`forbids`, owner the project's), as it was for a rival; a cycle takes a perhaps with no file as no link. Before, each
passed.

**The step's oracle.** Python's run of the imports (`ran_as_found`) excused a plain module whose name was not known or bound by a
statement that may not run, as a limit the plan states, so the random step could not see this. It excuses now only what is still a
limit: a `*` of the module, what only a `__getattr__` may give, what a module whose source is not read binds, and what a `*` import gives
it (which a cycle of the imports may not have given yet, the set `calls`' `cyc3m.py`). Every recorded set passes it on 3.12.

**The generator.** `ANY` (`native/conformance/record/py/random_rules.py`) holds a module that binds `X` only under a condition, and one
that binds it only by an import `yaml`'s own path may serve; its conftest modules already held `if not __name__:` with `ONE = 1`. With
the old reading and the tightened oracle, Python's run stops the evaluator on many projects of seeds 8411 to 8415, among them seed 8414
project 9 (`from .util import X`) and seed 8411 project 3 (`from conftest import ONE`); on the fix both differ in nothing.

Three recorded answers of the set `workspace` change in their words, recorded again by the oracle: a conftest whose name a `*` may give,
from `a` and from `d`, and one bound only under a condition; each verdict written by hand holds.

## Verification

- [x] Red test written first, by Python: Python raises on both imports of the set `cycles`' `maybe_plain.py` and `cond_plain.py`; their
      verdicts written by hand, a cause, failed on the engine as it was. Recorded on 3.12 to 3.15.
- [x] The random generator makes the shape above, and the step's oracle sees it: seed 8414 project 9 and seed 8411 project 3.
- [x] Sabotage row "modules: a plain module's name not known passes but for a file that bears it".

Deferred: none
