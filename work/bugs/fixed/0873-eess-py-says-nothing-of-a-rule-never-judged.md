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

`packages/py/tests/test_never_judged.py` writes 22 tests over a rule that has a violation, each forgetting its terminal in
its own way. Before the fix each passes.

## Root cause

The builder keeps no account of which rules were judged, and nothing asks.

## Fix

A step asks of the rule it makes whether anything can take it: the text it is written in is read with Python's own parser
(`packages/py/src/eess_py/_written.py`). Where nothing can, it raises a `TypeError` on the author's line, as eess-ts refuses a rule that
contradicts itself, so the test fails under pytest and unittest, a script stops, and `eess check` gives a finding for a rule
file that holds such a rule beside its `RULES`.

| Told of                                                                                             | What the error says to write              |
| --------------------------------------------------------------------------------------------------- | ----------------------------------------- |
| a statement that ends with the rule: `modules(p)….not_import(x)`                                    | `.check()`, or the rule in `RULES`        |
| a name of a function's own for it, never used, or only written on a line alone: `rule = …`, `rule`  | the same                                  |
| `check`, `warn` or `violations` of either, not called, on a line alone, asserted, or named and left | its parentheses, on the line it stands on |
| a chain with no condition, left in any of these ways                                                | a condition, and `.check()`               |

**It fails, and does not warn.** A finding with one correct answer must fail
([ADR-009](../../../adr/009-agent-first-failure-surfaces.md) rule 1), and this one has: judge it, by `.check()` or in the `RULES` of a rule file. The
errors name that, and no way to leave it unjudged (its rule 3): that a name which starts with `_` is left alone is said
in the README alone.

**Why not when the rule is let go,** as Python tells of a coroutine never awaited, and as the review of pull request #406 built
it (`__del__`). Measured under pytest 9.2.0:

- It cannot fail a test. An exception in `__del__` is ignored: with `-W error::` for a warning class of eess-py's own the test passes, and
  pytest's `PytestUnraisableExceptionWarning` stands in the summary. Only that one made an error too fails it, which turns
  every other such warning of the project's into a failure. A pytest plugin of eess-py's could fail it, under pytest alone.
- It is not certain. A function that returns several rules, of which each test judges one, is told of for all the others.

## What is left

**Not told of,** for something might judge it: a rule given a second name (`rule = rule.because("why")`), or a name given
twice; one put in a list, a tuple or a condition, held by an attribute or a module's name, handed to a function or
returned, and then judged by nobody. (A test that returns its rule gets pytest's own `PytestReturnNotNoneWarning`, and
passes.) Nor where the text cannot be read: at a prompt, in a notebook, in a zip or from a `.pyc` alone, made by `exec`, or run by a Python
told to keep no columns (`-X no_debug_ranges`). Two forms have records of their own:

- `rule.check`, not called, of a rule made elsewhere, as in a parametrized test:
  [bug 0891](./0891-a-terminal-not-called-of-a-rule-made-elsewhere-passes.md), which gave the README a form that has none.
- A result of `violations()` that nothing reads: [bug 0890](../0890-a-result-of-violations-that-nothing-reads-passes.md).

The family's question stays open in [bug 0872](../0872-a-rule-whose-terminal-is-never-called-passes-its-test.md).

**Refused, though right,** known and left:

- A file saved while the run is under way, where the saved text no longer judges the rule and the running code does. The next
  run agrees with the error.
- Code rewritten before it runs, under the real file's name and positions, where the rewriting judges the statement. The review made
  one by hand; no tool it tried does it.
- A rule that a patched `Terminals.__init__` puts aside to judge it later: the text does not show it.
- A function that reads its caller's names by a helper of the author's own (`locals()`, `pdb.set_trace()` and a frame's `f_locals` are seen).
- A test that a chain with no condition has no terminal, by touching it: `with pytest.raises(AttributeError): modules(p).that().check`. With the
  parentheses it passes.

## Verification

- [x] Red test written first: `packages/py/tests/test_never_judged.py`, each of the 22 forms on the author's line under pytest; one
      under unittest, in a script and in `eess check`.
- [x] The remedy each error names, written into each form, judges the rule ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md) rule 2).
- [x] Nothing is said, run with `-W error`, of a base chain used twice, `RULES` through `rules_of` and `eess check`, a rule in a fixture, a
      parametrized one, one alive when the interpreter ends, one lost to an exception before it is judged, one of several a
      function returns, one put in a list through `map`, one only looked at (`.plan()`, `.id`, `.project`), one beside a stop in the
      debugger, and a terminal looked up to see that it is there.
- [x] A break of each branch, 31 of them, is red.
