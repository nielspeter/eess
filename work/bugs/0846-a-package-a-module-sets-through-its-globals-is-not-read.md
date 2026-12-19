# Bug 0846: a `__package__` a module sets through its globals is not read

## Status

- **State:** Draft
- **Severity:** Medium — measured: a false green, on a rare and deprecated spelling. The rule below passes, while Python never loads
  the file the rule allows and binds another package's name instead.
- **Origin:** self-found · the re-check of pull request #401 (its F4), 2026-12-19
- **Reported:** 2026-12-19

## Symptom

[Bug 0843](./fixed/0843-a-relative-import-is-read-without-the-package-a-module-sets-for-itself.md) reads a relative import as not known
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

`sets_own_package` reads the symbol table. Each way of B1's list in
[bug 0842](./fixed/0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md) (`globals()`, `vars()`, `exec`, the module object,
…) may set `__package__` too.

## Fix

Not designed. The direction is to read a module that may give itself names (`may_add`, [bug 0842](./fixed/0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md)) as one that may set its own
`__package__`, on both sides. Part of the fix is the generator: it writes only `__package__ = '{t}.inner'`, and must make the
`globals()` form.

## Verification

- [ ] Red test written first, by Python: the rule above as a case
- [ ] The random generator makes the `globals()` form
