# Plan 1067: eess-py combines an author's predicates

## Status

- **State:** Done — built 2026-12-28 in one pull request into `eess-py-next`, and closed with it.
  Before that: Ready, one task, taken as it stood from its row: it waited for nothing and needed no
  decision of the owner's.
- **Priority:** Medium — an author cannot write it today and is told so by name; no verdict of a rule
  that is judged today moves.
- **Effort:** Small — one pull request, about half a day.
- **Created:** 2026-12-28
- **Context:** task 59 of [plan 1062](../1062-eess-py-after-its-first-release.md) (group C), which was
  task 59 of [plan 0686](./0686-eess-py-the-python-dialect-on-the-native-engine.md). Its row
  there says it "needs nothing" and waits for no other task of the group.

## Problem

An author of eess-py's rules writes a predicate of their own as a function of one element
(`define_predicate("take a flag", takes_a_flag)`), and has no way to say "this one and not that one"
of two of them but to write a third function by hand. The family has the words: `and()`, `or()` and
`not()` in TypeScript, `and_()`, `or_()` and `not_()` in Python's `eess`, which eess-md's Python rules
use already. eess-py's package does not offer them, and a rule that takes them from `eess` is refused
when it is judged: ``satisfy() was given a function with `chain`, which eess-py does not read``.

Writing the third function by hand is also where an author gets
[ADR-021](../../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) wrong. A function that
cannot judge an element raises `CannotJudge`; a hand-written `not a(e)` or `a(e) and b(e)` then cannot
judge wherever one of the two cannot, though `b` alone may answer "no" and decide it.

## Decisions

- **The words are the kernel's, and eess-py hands them on**: `and_`, `or_` and `not_` are generated
  into `eess` from the kernel's description already; eess-py's description names them among what it
  takes from the kernel (`reExports`), as it names `definePredicate`, and its builder is generated
  again ([ADR-027](../../../adr/027-every-host-language-writes-every-dialect.md) clause 2). Nothing is
  written by hand in eess-py's builder, and nothing new is described.
- **The kernel compiles the combination and runs it, called from Python**
  ([ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 17:
  "Python runs nothing"): `eess_binding.Predicates`, which the binding has had since that clause was
  built. Python holds what the clause lets a host hold: the tree, its leaves, the memo slots and the
  refusal. No `all()`, `any()` or `not` over an author's answer is written in Python.
- **A leaf is the author's function, asked once of an element**, however often the tree names it: its
  `undecided()` is the `CannotJudge` it raised, its `test()` the answer. A leaf is asked as a
  predicate alone is asked (`eess._functions`), so whatever else it raises, and an answer that is
  neither `True` nor `False`, refuses the rule by the same names, with the leaf's own name.
- **Three values, as the kernel says them** ([ADR-021](../../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)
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

`native/api/eess-py.json` (three `reExports`); `packages/py/src/eess_py/_builder.py` and `_steps.py`
(generated), `__init__.py`, `_runtime.py` (its `writing()`, and `request()` by it);
`packages/core/python/src/eess/_combined.py` (new), `_functions.py`, `_values.py`, `internal.py`;
`packages/py/tests/test_combined.py` (new), `test_types.py` and its two typed files;
`packages/core/python/tests/test_functions.py`; `docs/python.md`, `native/ci/docs_python.py`;
`packages/py/README.md`.

## Test inventory

| test                                                                                                                     | holds                                                                                                                                                                                                                                                                                                                                                                                                                       |
| ------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `packages/py/tests/test_combined.py`, 50 tests through `.check()`, `.violations()`, `.warn()` and `python -m eess check` | the three keep what they say, and the rule's sentence says it; twelve combinations of a function that cannot judge, in three values, none waived; two causes of one element; the order asked, and none after the one that decided; once of an element; a function that raises, leaves the process or answers no `bool`, first, last, under `not_` and nested; a `CannotJudge` its function caught; the plan and the request |
| `packages/core/python/tests/test_functions.py`, four tests with a dialect that is none of eess's                         | one predicate to an engine that reads no combination and the tree to one that does; a predicate of another kind left as written; a field that is not known, with no answer; a "cannot judge" refused where the engine makes no finding of one                                                                                                                                                                               |
| `packages/py/tests/test_types.py`                                                                                        | the three are typed: two right chains and one wrong one, by mypy `--strict`                                                                                                                                                                                                                                                                                                                                                 |
| `native/ci/docs_python.py`                                                                                               | the page's example says what the page shows, by `eess check` and by `.check()`                                                                                                                                                                                                                                                                                                                                              |

**Red first.** On the sources before the change the file does not import (`cannot import name 'and_'
from 'eess_py'`); with the three taken from `eess` instead, 49 of its 50 tests fail, 46 of them on
``satisfy() was given a function with `chain`, which eess-py does not read``. **Each deciding branch
broken in a copy, once:** a leaf that cannot judge says nothing (13 tests red), a function asked again
by each leaf (2), an answer that is no `bool` taken as it is (12), `or_` read as `and_` (12), the tree
sent to the engine (47), a field that is not known answered "no" (3), `not_` dropped (8).

**As they were:** the kernel's recorded combination cases through the binding
(`native/crates/eess-seam-python/tests/test_predicates.py`: no Rust changed); the case replay in Python
(`scripts/api/replay-python.test.mjs`: eess-md's 1,459 plans, eess-gherkin's 14 and eess-mermaid's 30,
none otherwise than recorded), which holds every recorded plan with a combination: eess-py has no
recorded plan with a function of its author's, for a recorded case has no host to ask.

## Limits

- **The sentence has no brackets of its own.** `and_(a, or_(b, c))` says "a and b or c", as the
  kernel's twin says it in TypeScript; `not_` alone brackets what it negates.
- **The same function under two descriptions is asked once**, by the description of the leaf the
  kernel reached first, which is the one a refusal names.
- **Where an engine takes no "cannot judge"** (no dialect of eess's whose plans are written this way:
  eess-py's takes it everywhere), one raised by any function of a combination refuses the rule, though
  another's answer would have decided.

## Out of scope

- A combination that holds a predicate which is not the author's own function: eess-py has none (its
  filters are steps of the builder), and one of another dialect's is refused by the engine as before.
- eess-py's engine reading the tree. It is what eess-py's TypeScript builders will need, for a
  TypeScript host runs the kernel's list itself: with those builders
  ([plan 1062](../1062-eess-py-after-its-first-release.md), "Out of scope").
- `and_`, `or_` and `not_` over conditions: the family has none.

## Progress

- [x] Task 59 (2026-12-28): the three from `eess_py`, judged by the kernel's list; its tests, the page
      and the README. Decided on the way, each said under Decisions: the combination is one predicate
      in the request and the tree in the plan, so eess-py's engine is as it was; and a Python file that
      a rule judges is held by `native/ci/docs_python.py` where what a command said names it at a line.
