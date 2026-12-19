# Bug 0844: the evaluator reads two declined shapes otherwise than the engine

## Status

- **State:** Draft
- **Severity:** Medium — no verdict passes that should fail by either of these alone, but the comparison of the engine and the
  reference evaluator would go red on them, and the evaluator is the one that is not the engine's mirror: two gaps of the same cause.
- **Origin:** self-found · the re-check of the later commits of pull request #395 (the branch of
  [bug 0791](./fixed/0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)), 2026-12-19
- **Reported:** 2026-12-19

## Symptom

**A zip archive on the path.** The engine declines a module a zip archive on `sys_path` may hold (`Decline::ZipPathEntry`); the
evaluator's `why_declined` has no clause for it, so where the engine reads a binding by such an import as not known, the evaluator reads
it as binding nothing.

```python
# p_zipmod.py, a plain module; sys_path holds lib.zip, which holds other.py only
try:
    from inzip import util
except ImportError:
    pass
```

`onlyImport(files("src/p_zipmod.py"))` asked of `from p_zipmod import util`: the engine green (`Unknown` of a plain module, which is
[bug 0841](./fixed/0841-a-plain-module-s-name-not-known-passes-where-one-not-bound-is-red.md)), the evaluator red ("binds no `util`"),
Python raises. The same in a package (`o_zippkg/__init__.py`) is red on both, in other words.

**A declined binding as a rule's target.** `notCall("declining.util")`, where `declining/__init__.py` binds `util` only by
`from widened.nothere import util` under `try` (`widened` calls `extend_path`): the evaluator says the target names nothing,
"`declining` binds no `util`" (it loads the module in Python), and the engine says nothing of the target (`defined.rs` counts any binding
in the symbol table). Both are red there through the call's own cause.

## Reproduction

The fixtures above, in sets in the form of `native/conformance/cases/py-rules/cycles`, `"environment": {"sys_path": ["lib.zip"]}` for
the first; the engine's answer by the seam's `judge` example, the evaluator's by `rules.judge`.

## Root cause

Not looked into beyond where it is: the evaluator mirrors four of the engine's declines that an import can meet (`why_declined` in
`native/conformance/record/py/rules.py`), not the zip archive; and it reads a target's names by loading the module, where the engine reads
its symbols.

## Fix

Not designed. Part of the fix is the random generator: it makes no zip path entry, and no rule whose target is a name bound only by a
declined import, so CI cannot see either. It must make each shape.

## Verification

- [ ] Red test written first
- [ ] The random generator makes each shape above
