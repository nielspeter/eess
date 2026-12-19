# Bug 0846: a `__package__` a module sets through its globals is not read

## Status

- **State:** Fixed — 2026-12-19, on the branch `eess-py-bindings-2`: a module that may give itself names may set its own `__package__`, so its relative imports are not known, on both sides.
- **Severity:** Medium — measured: a false green, on a rare and deprecated spelling. The rule below passes, while Python never loads
  the file the rule allows and binds another package's name instead.
- **Origin:** self-found · the re-check of pull request #401 (its F4), 2026-12-19
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-19

## Symptom

[Bug 0843](./0843-a-relative-import-is-read-without-the-package-a-module-sets-for-itself.md) reads a relative import as not known
in a module that sets its own `__package__`. It sees `__package__` set only as a symbol of the module's own, or set from a function by
`global` or by `:=` (`sets_own_package`, `native/crates/eess-py-native/src/bindings.rs`). It does not see a `__package__` set through
the module's globals.

```python
# g2_globals/__init__.py
globals()['__package__'] = 'other_pkg.inner'
from .. import util
```

Here `g2_globals/util.py` is `x = 1`, and `other_pkg/__init__.py` is `util = 1`. Python 3.13 binds `other_pkg`'s `util` (1) on
`from g2_globals import util`, with a `DeprecationWarning`, and never loads `g2_globals/util.py`. On this branch's engine:

| rule over `from g2_globals import util`           | Python                                       | engine                           |
| ------------------------------------------------- | -------------------------------------------- | -------------------------------- |
| `onlyImport(files("src/g2_globals/util.py"))`     | never loads that file, and takes `other_pkg` | **green**                        |
| `onlyImport(files("src/g2_globals/__init__.py"))` |                                              | red: "imports `g2_globals.util`" |

The evaluator reads the same, so the comparison of the two does not see it. Python's run of the imports (`ran_as_found`) flags it.

## Reproduction

The reviewer's set `g2_globals` (above), in the form of `native/conformance/cases/py-rules/cycles`. The engine's answer comes from the
seam's `judge` example.

## Root cause

`sets_own_package` read only the symbol table. Each way of
[bug 0842](./0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md)'s `may_add` (`globals()`, `vars()`, `exec`, a
frame's globals, the module object, …) may set `__package__` too.

**Since the merge of pull request #401, the reviewer's own shape reads red, as Python wants.** `from .. import util` from a top-level
package goes past it, and is not known. The shape that stays open is a relative import inside the package:

```python
# g2_pkg/__init__.py
globals()['__package__'] = 'other_pkg'
from . import util
```

Python 3.13 loads `other_pkg` and never `g2_pkg.util`. The committed reading took `from . import util` as an import of `g2_pkg`'s own,
so `onlyImport(files("src/g2_pkg/__init__.py", "src/g2_pkg/util.py"))` over the package passed: a false green.

## Fix

A module that may give itself names its code does not spell (`may_add`) may set its own `__package__`. Its relative imports are not known,
on both sides, as for one whose own statements set it
([bug 0843](./0843-a-relative-import-is-read-without-the-package-a-module-sets-for-itself.md)), in what it binds, what each
imports, and what a `*` of the package takes. The why says which: "this module sets its own `__package__`" where its statements do,
"this module may set its own `__package__`" where only `may_add` holds. Python's run of the imports (`ran_as_found`) takes both as
causes. The reading moves only toward not known.

**What it costs, measured.**

- `may_add` is broad (any `setattr`, any read of `sys.modules`), so a relative import in such a module is a cause now.
- On the recorded sets, every set recorded again on 3.12, no answer moved but this record's case.
- On an adopter's workspace, checked with a build of this tree, findings are unchanged.
- A narrower reading, by the key a store writes, needs a fact of the stores a module makes:
  [bug 0850](../0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md)'s `stores`. It can be narrowed there.

**Case:** in `cycles`, "a relative import under a **package** set through globals, its own package's files allowed": a cause. The
committed evaluator read it green.

**Generator:** `INITS` makes `globals()['__package__'] = '{t}.inner'` before a relative import. With this reading taken out of the
evaluator, seed 846's rules step (60 projects) differs from project 1 on; on the fix, all three steps pass on it.

**Sabotage row:** "binds: a module that may give itself names keeps its own **package**". The row of [bug 0843](./0843-a-relative-import-is-read-without-the-package-a-module-sets-for-itself.md)'s reading moves to its
changed line.

## Verification

- [x] Red test written first, by Python: the case above.
- [x] The random generator makes the `globals()` form: seed 846.

Deferred: none
