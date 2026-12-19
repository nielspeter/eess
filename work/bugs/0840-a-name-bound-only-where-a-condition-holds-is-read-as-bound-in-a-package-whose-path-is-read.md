# Bug 0840: a name bound only where a condition holds is read as bound in a package whose path is read

## Status

- **State:** Draft
- **Severity:** High — a false green. `onlyImport` passes `from pkg import util` as taking what `pkg` binds, where Python raises
  `ImportError`, for `pkg` binds `util` only under a condition that does not hold, or binds it and takes it away again.
- **Origin:** self-found · the re-check of the later commits of pull request #395 (the branch of
  [bug 0791](./fixed/0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)), 2026-12-19
- **Reported:** 2026-12-19

## Symptom

Each `__init__` below is a package `pX` of a root `known/src`, and `known/src/takes_pX.py` says `from pX import util`. The rule is
`onlyImport(files("src/pX/__init__.py"))` asked of `src/takes_pX.py`: it is green exactly where the import is read as taking `pX`'s
binding.

```python
# a_cond0/__init__.py
if False:
    util = 1
```

```python
# b_del0/__init__.py
util = 1
del util
```

```python
# k_cond_found/__init__.py   (provider.py, beside it, defines util)
if False:
    from provider import util
```

Python 3.13 and 3.15 raise `ImportError` on each `from pX import util`. The engine and the reference evaluator are green on each, and
agree, so the comparison of the two cannot see it; Python's own run of the import (`ran_as_found`) stops the evaluator on each. The
same with a declined import beside it (`try: from widened.nothere import util`, `widened` calling `extend_path`) is green alike. The same
`__init__` with `extend_path` put first is a cause on both sides.

## Reproduction

Make the fixture above, a set in the form of `native/conformance/cases/py-rules/cycles`, and record it with
`python3 -I native/conformance/record/py/rules.py <set> python3.13`: it stops with "Python raises ImportError, and it is read as …".

## Root cause

Not looked into beyond where it is. `binds_otherwise` (`native/crates/eess-py-native/src/bindings.rs`) answers that the module binds the
name for any assignment with a value, and a found import answers it for certain, whatever condition is over it or whatever `del` comes
after. `Modules::named_from` (`native/crates/eess-py-native/src/modules.rs`) asks `always_binds` of a package that sets its own path, and
not of one whose path is read: there `Binds::Yes` is taken as the package's binding with nothing more asked. The evaluator reads it alike.

## Fix

Not designed. The shape found: ask whether the package always binds the name in the branch whose path is read as well, on both sides,
`Yes` and not always being a cause. Part of the fix is the random generator: it puts `{m} = 1` and `del {m}` only behind `extend_path`
(`INITS` in `native/conformance/record/py/random_rules.py`), the branch that asks `always_binds`, and makes no conditional binding or
conditional import in a package whose path is read, so CI cannot see this. It must make each shape.

## Verification

- [ ] Red test written first, by Python
- [ ] The random generator makes each shape above
