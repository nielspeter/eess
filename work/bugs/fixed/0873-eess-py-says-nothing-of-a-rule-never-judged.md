# Bug 0873: eess-py says nothing of a rule that is written and never judged

## Status

- **State:** Fixed — 2026-12-22, on `eess-py-forgotten`.
- **Severity:** High — a false green, as [bug 0872](../0872-a-rule-whose-terminal-is-never-called-passes-its-test.md), whose part for eess-py this is.
- **Origin:** self-found · the review of pull request #406, its F6
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-22

## Symptom

A test that writes a rule and calls no terminal passes under pytest, in each form of
[bug 0872](../0872-a-rule-whose-terminal-is-never-called-passes-its-test.md)'s table, and no line of the run names it.

## Reproduction

`packages/py/tests/test_never_judged.py` writes 17 tests over a rule that has a violation, each forgetting its terminal in
its own way. Before the fix: `17 passed`.

## Root cause

The builder keeps no account of which rules were judged, and nothing asks.

## Fix

Each step asks the text it is written in whether anything can take the rule it makes (`packages/py/src/eess_py/_written.py`),
and raises a `TypeError` where nothing can. That is so where

- the statement ends with the rule, or with an attribute of it that is not called: `modules(p)….not_import(x)`, `….check`,
  `assert ….check`;
- or a function gives the rule a name of its own, and does no more than that with it: `rule = …` never read, then `rule`,
  `rule.check`, `assert rule.check`.

A chain with no condition yet is told of too, in words of its own. The step raises where the author wrote it, as eess-ts refuses
a rule that contradicts itself, so the test fails under pytest and unittest, a script stops, and `eess check` gives a finding for
a rule file that holds such a rule beside its `RULES`. A name that starts with `_` says that the rule is not to be judged.

**It fails, and does not warn.** A finding with one correct answer must fail
([ADR-009](../../../adr/009-agent-first-failure-surfaces.md) rule 1), and this one has: end the rule with `.check()`, or hold it in `RULES`.

**Why not when the rule is let go,** as Python tells of a coroutine never awaited, and as the review built it (`__del__`).
Measured under pytest 9.2.0:

- It cannot fail a test. An exception in `__del__` is ignored: with `-W error::` for a warning class of eess-py's own the test passes, and
  pytest's `PytestUnraisableExceptionWarning` stands in the summary. Only that one made an error too fails it, which turns
  every other such warning of the project's into a failure. A pytest plugin of eess-py's could fail it, under pytest alone.
- It is not certain. A function that returns several rules, of which each test judges one, is told of for all the others. A rule in
  an object let go is not always one its author forgot.

The text is certain: where it gives the rule to nothing, nothing can judge it, whatever runs.

**What it does not tell of,** for something might judge it: a rule handed to a function, put in a list, held by an attribute or a
module's name, or returned, and then judged by nobody. (A test that returns its rule gets pytest's own
`PytestReturnNotNoneWarning`, and passes.) Nor a rule whose text cannot be read: typed at a prompt, made by `exec`, or run by a Python told to keep no columns
(`-X no_debug_ranges`). The family's
question stays open in [bug 0872](../0872-a-rule-whose-terminal-is-never-called-passes-its-test.md).

## Verification

- [x] Red test written first: `packages/py/tests/test_never_judged.py`, each of the 17 forms on the author's line under pytest; one
      under unittest, in a script and in `eess check`.
- [x] Each remedy the words name clears it ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md) rule 2).
- [x] Nothing is said, run with `-W error`, of a base chain used twice, `RULES` through `rules_of` and `eess check`, a rule in a fixture, a
      parametrized one, one alive when the interpreter ends, one lost to an exception before it is judged, one of several a
      function returns, one put in a list through `map`, and one only looked at (`.plan()`, `.id`).
