# Plan 1067: eess-py combines an author's predicates

## Status

- **State:** Ready — one task, taken as it stands from its row: it waits for nothing and needs no
  decision of the owner's.
- **Priority:** Medium — an author cannot write it today and is told so by name; no verdict of a rule
  that is judged today moves.
- **Effort:** Small — one pull request, about half a day.
- **Created:** 2026-12-28
- **Context:** task 59 of [plan 1062](./1062-eess-py-after-its-first-release.md) (group C), which was
  task 59 of [plan 0686](./completed/0686-eess-py-the-python-dialect-on-the-native-engine.md). Its row
  there says it "needs nothing" and waits for no other task of the group.

## Problem

An author of eess-py's rules writes a predicate of their own as a function of one element
(`define_predicate("take a flag", takes_a_flag)`), and has no way to say "this one and not that one"
of two of them but to write a third function by hand. The family has the words: `and()`, `or()` and
`not()` in TypeScript, `and_()`, `or_()` and `not_()` in Python's `eess`, which eess-md's Python rules
use already. eess-py's package does not offer them, and a rule that takes them from `eess` is refused
when it is judged: `satisfy() was given a function with "chain", which eess-py does not read`.

Writing the third function by hand is also where an author gets
[ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) wrong. A function that
cannot judge an element raises `CannotJudge`; a hand-written `not a(e)` or `a(e) and b(e)` then cannot
judge wherever one of the two cannot, though `b` alone may answer "no" and decide it.

## Decisions

- **The words are the kernel's, and eess-py hands them on**: `and_`, `or_` and `not_` are generated
  into `eess` from the kernel's description already; eess-py's description names them among what it
  takes from the kernel (`reExports`), as it names `definePredicate`, and its builder is generated
  again ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 2). Nothing is
  written by hand in eess-py's builder, and nothing new is described.
- **The kernel compiles the combination and runs it, called from Python**
  ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 17:
  "Python runs nothing"): `eess_binding.Predicates`, which the binding has had since that clause was
  built. Python holds what the clause lets a host hold: the tree, its leaves, the memo slots and the
  refusal. No `all()`, `any()` or `not` over an author's answer is written in Python.
- **A leaf is the author's function, asked once of an element**, however often the tree names it: its
  `undecided()` is the `CannotJudge` it raised, its `test()` the answer. A leaf is asked as a
  predicate alone is asked (`eess._functions`), so whatever else it raises, and an answer that is
  neither `True` nor `False`, refuses the rule by the same names, with the leaf's own name.
- **Three values, as the kernel says them** ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)
  clause 2): a "no" decides `and_`, a "yes" decides `or_`, whatever the other cannot judge; otherwise
  what cannot be judged is a cause of the element, each leaf's own. `not_` of "cannot judge" is
  "cannot judge". Inputs are asked in the order written, and an input after the one that decided is
  not asked: `and_(is_public, reads_its_default)` never asks the second of a private function.
- **The plan a rule shows holds the tree**, as TypeScript's builder writes it (`rule.plan()`), so that
  the two hosts' plans of one rule are one plan. **The request eess-py's engine is sent holds the
  combination as one predicate of the host's**, with the sentence the kernel's twin gives it
  (`a and b`, `a or b`, `not (a)`): eess-py's engine reads no tree and is not changed. eess-md's
  engine reads the tree itself, as it replays stock, and its Python rules are sent it as before.

## The task

| what                                                                                                                                                                                                                                                                                | proves                                                                                                                                                                                                                                                                                                                                                                                               |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `and_`, `or_` and `not_` over predicates of the author's own, from `eess_py`; the combination written into the engine's request as one predicate, and judged by `eess_binding.Predicates` over leaves that ask the author's functions (`eess._combined`, `eess.internal.Combining`) | red first, through a rule file run by `eess check` and by `.check()`: the three, refused before; a leaf that cannot judge, in each combination, as strong Kleene; a leaf that raises, or answers no `bool`, ends the rule in each; a leaf asked once of an element; the kernel's recorded combination cases through the binding, as they were; the page's example, run by `native/ci/docs_python.py` |

## Files changed

`native/api/eess-py.json` (three `reExports`); `packages/py/src/eess_py/_builder.py` (generated) and
`__init__.py`; `packages/py/src/eess_py/_runtime.py` (its `writing()`);
`packages/core/python/src/eess/_combined.py` (new), `_functions.py`, `internal.py`;
`packages/py/tests/test_combined.py` (new); `docs/python.md`; `packages/py/README.md`.

## Out of scope

- A combination that holds a predicate which is not the author's own function: eess-py has none (its
  filters are steps of the builder), and one of another dialect's is refused by the engine as before.
- eess-py's engine reading the tree. It is what eess-py's TypeScript builders will need, for a
  TypeScript host runs the kernel's list itself: with those builders
  ([plan 1062](./1062-eess-py-after-its-first-release.md), "Out of scope").
- `and_`, `or_` and `not_` over conditions: the family has none.

## Progress

- [ ] Task 59: the three from `eess_py`, judged by the kernel's list; its tests, the page and the
      README.
