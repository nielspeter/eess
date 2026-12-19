# Bug 0844: the evaluator reads two declined shapes otherwise than the engine

## Status

- **State:** Fixed — 2026-12-19, on the branch `eess-py-bindings`: the evaluator declines what a zip archive on the path may hold, as the engine does, and reads a rule's target from what the module's source binds; the random generator makes both shapes.
- **Severity:** Medium — no verdict passes that should fail by either of these alone, but the comparison of the engine and the
  reference evaluator would go red on them, and the evaluator is the one that is not the engine's mirror: two gaps of the same cause.
- **Origin:** self-found · the re-check of the later commits of pull request #395 (the branch of
  [bug 0791](./0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)), 2026-12-19
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-19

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
[bug 0841](./0841-a-plain-module-s-name-not-known-passes-where-one-not-bound-is-red.md)), the evaluator red ("binds no `util`"),
Python raises. The same in a package (`o_zippkg/__init__.py`) is red on both, in other words.

**A declined binding as a rule's target.** `notCall("declining.util")`, where `declining/__init__.py` binds `util` only by
`from widened.nothere import util` under `try` (`widened` calls `extend_path`): the evaluator says the target names nothing,
"`declining` binds no `util`" (it loads the module in Python), and the engine says nothing of the target (`defined.rs` counts any binding
in the symbol table). Both are red there through the call's own cause.

## Reproduction

The fixtures above, in sets in the form of `native/conformance/cases/py-rules/cycles`, `"environment": {"sys_path": ["lib.zip"]}` for
the first; the engine's answer by the seam's `judge` example, the evaluator's by `rules.judge`.

## Root cause

The evaluator mirrors four of the engine's declines that an import can meet (`why_declined` in
`native/conformance/record/py/rules.py`), not the zip archive; and it reads a target's names by loading the module, where the engine reads
its symbols.

## Fix

The engine is right in both, by its own data, and the evaluator is brought to it; no engine code changes.

- **A zip archive on the path.** The evaluator reads importlib's answers as the engine's resolver searches: a top-level module that no
  root and no folder of the path before the first file on it holds (Python's answer not-found, the standard library's by its name, a
  namespace package, or a file found through that entry or a later one), and every module under it, is declined
  (`Reading.unzipped`, `native/conformance/record/py/rules.py`), and `why_declined` says why in the engine's words. The random step showed
  that a clause in `why_declined` alone was not the mirror: with the zip at the end of the path the engine declines `import contextlib`
  too, which Python's oracle answers as the standard library's by its name. Python's run of the imports (`ran_as_found`) takes such a
  reading as declined, as it takes a package that sets its own `__path__`.
- **A declined binding as a rule's target.** The evaluator reads what the module's source binds by its own statements, as `defined.rs`
  does, whether or not Python loaded the module (it read the source only where Python could not load it). `declining.util` then names
  something, as in the engine: the name is written, which is what a target is checked for; whether the import runs is the call's own
  question.

Where a reading turns from certain to not known: only the evaluator's, for a module a zip archive may hold. Every consumer then reads it
as the engine reads a declined module: an import of it is unplaced, a cause by the decline's words; what a module binds by `from` it is
not known (`by_its_imports`'s `may`), so `from zipped_mod import util` is a cause by "whether `zipped_mod` binds `util` is not read"
(the plain module by [bug 0841](./0841-a-plain-module-s-name-not-known-passes-where-one-not-bound-is-red.md), the package as before);
and a rule's target under it is declined by the same words. No engine reading changes.

The random generator makes both shapes (`native/conformance/record/py/random_rules.py`, `random_names.py`): a zip archive at the end of
the path of one project in ten, and in every names project a module `common` that binds `gone` only under `try` by an import a package's
own path may serve, which a `notCall` rule asks for. Seed 844 (20 projects) shows it: with the committed evaluator the names step
differs at `notCall("common.gone")` in every project and the rules step in project 12, whose path holds `proj/lib.zip`; on the fix all
three steps differ in nothing.

## Verification

- [x] Red test written first: in the set `cycles`, the rules "a name a plain module binds only by an import a zip archive on the path
      may serve, the module alone allowed" and its package twin, with `sys_path: ["lib.zip"]`, where the committed evaluator read "binds no
      `util`" and the engine "not read". In the set `calls`, "a target a package binds only by an import its own path may serve", where the
      committed evaluator said the target names nothing and the engine said nothing. Python raises on both zip imports. Recorded on 3.12 to
      3.15, each zip rule by hand; every other set recorded again on 3.12 with no answer changed. A rule over the zip import itself was
      dropped: the decline names the entry by its absolute path, so its words cannot be recorded in a case that runs on another machine;
      the random step compares them, both sides in one place.
- [x] The random generator makes each shape above: seed 844, before and after.
- [x] Sabotage row "resolve: a file on the path is passed over, as a folder that holds nothing": the engine's decline had no row; it
      is red under the resolver's own `a_search_entry_that_is_a_file_is_declined_by_name` and under the rule cases above.

- [x] The random step's cycle oracle (`fails_as_a_cycle`) excuses a module a zip archive on the path declines, as the engine and evaluator do: CI's seed 550685595 project 14 (a namespace package `tests` under a root, with `proj/lib.zip` on the path) and seed 8502 project 12, red on the commit the review checked and green on the fix.

Deferred: none
