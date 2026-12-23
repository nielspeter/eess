# Bug 0927: the reason under one order of the roots is said as if it held under all

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-bug-0927`: an import that each order of the roots does not know for a reason of its own is said to turn on which root comes first, as one that only some order knows is since [bug 0790](./0790-the-runs-law-is-red-where-two-runs-read-one-file-as-two-modules.md).
- **Severity:** Low. No verdict was wrong: each of the two is a finding that nothing suppresses. The author was told one of two reasons, each
  true where one root comes first and false where the other does, and so to install a package that would change nothing. The random step
  of CI goes red on it by chance, whatever a pull request changes.
- **Origin:** self-found · the random step of [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), seed
  78823698, project 45
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

`from space.core import missing`, where the root `one` holds a package `space` without `core`, and the root `two` one with `core`, which
sets its own `__path__`. Python, on 3.12 to 3.15:

- `one` first: `ModuleNotFoundError: No module named 'space.core'`
- `two` first: `ImportError: cannot import name 'missing' from 'space.core'`

`notImport` and `beFreeOfCycles` said the one or the other as if it held under both. Which one turned on something that has nothing to do
with it: whether another run of pytest is in the same request. The run asked alone said "`space.core` is neither a module of the project
nor installed in this environment; install the package…". The same run asked with the project's own said "no folder holds
`space.core.missing`, and the package `space` sets, or may set, its own `__path__`; make the package a namespace package…".

`onlyImport` said it right in both: "it is `one/space/__init__.py` (which holds no `core`) or `two/space/core/__init__.py` (which binds no
`missing`), by which root comes first; give the modules names of their own, …".

## Reproduction

```bash
python3.12 -I native/conformance/record/py/random_rules.py python3.12 --seed 78823698 --number 45 --keep <folder>
```

Three rules of the project break the law of its runs, "the runs' findings are not the runs' own alone". The law is right: a run says the
same alone and beside others.

## Root cause

An import is read under each order of the roots. Where each order had a reason, the import rules (`Condition::say`,
`native/crates/eess-py-native/src/imports.rs`) and the cycles (`Cycles::depend`, `cycles.rs`) said "the first by its words". So a reason
that holds under one order was said of all, which is what [bug 0790](./0790-the-runs-law-is-red-where-two-runs-read-one-file-as-two-modules.md) mended for an order that has none. And the words of one reason
turn on the other runs: "`space.core` is neither…" becomes "only another run of pytest finds `space.core`…" where another run
finds it, which sorts after "no folder holds…" and not before. The reference evaluator read it alike.

## Fix

[Bug 0790](./0790-the-runs-law-is-red-where-two-runs-read-one-file-as-two-modules.md)'s way, for this too: one reason under every order is said, and where the orders have reasons of their own, `turns_on_the_roots` says
which file it is under each and what that one lacks. Those words come from the files, so they do not turn on the runs. Nothing new is
named. An import that is found wrong under every order still says one of them: that finding holds whichever root is first. Engine and
evaluator alike.

## Verification

- [x] Red test written first: two rules of the set `workspace` over the shape above, one asked for imports and one for cycles, recorded by Python 3.12 to 3.15. The engine
      before answers neither as its verdict, written by hand, says.
- [x] The seed whole, and one more (9273): 80 projects and 480 rules each, 0 differ. The comparison had two corrected laws of its own by then, which come in the next pull
      request; neither touches this bug.
- [x] Every recorded set: no verdict and no place moves. Six older rules get other words, one of `cycles`, two of `identity` and three of `workspace`, and so do the verdicts
      written by hand for them. One had the old way in its note: "of two reasons, the first by its words".
- [x] One of those six showed that the words could say too much: a file that its package may have moved away from was said to be the one. It is now said to be that "or another
      file, or none", with the package that sets its own `__path__`.
- [x] Sabotage: six rows, four of them new. Five are red. The sixth, an older one, survived: it had been moved to a condition that no longer decided anything, for what comes
      after it says the same words. It breaks the collecting of the reasons now, which is the defect of
      [bug 0790](./0790-the-runs-law-is-red-where-two-runs-read-one-file-as-two-modules.md) itself, and its own run is a condition of the merge. A seventh, older one went with
      the code it broke.

Deferred: none
