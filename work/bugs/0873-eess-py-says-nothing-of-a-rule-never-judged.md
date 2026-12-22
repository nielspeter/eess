# Bug 0873: eess-py says nothing of a rule that is written and never judged

## Status

- **State:** Draft
- **Severity:** High — a false green, as [bug 0872](./0872-a-rule-whose-terminal-is-never-called-passes-its-test.md), whose part for eess-py this is.
- **Origin:** self-found · the review of pull request #406, its F6
- **Reported:** 2026-12-22

## Symptom

A test that writes a rule and calls no terminal passes under pytest, in each form of
[bug 0872](./0872-a-rule-whose-terminal-is-never-called-passes-its-test.md)'s table, and no line of the run names it.

## Root cause

The builder keeps no account of which rules were judged, and nothing asks. Python itself has the means: a coroutine that
is never awaited is told when it is let go (`RuntimeWarning: coroutine '…' was never awaited`).

## Fix

Not built. The review ran one in a copy, about ten lines: a step marks the chain it was taken from as used, a terminal or
`plan()` marks the rule, and `Terminals.__del__` warns of a rule that was never used, unless the interpreter is ending. It
named three of the forms, each on its own line of pytest's summary; a chain used for two rules, and a `RULES` list judged through
`rules_of`, were not told of; over five of eess-py's test files (96 tests) it spoke twice, both times of a rule its
test never judges. Open: whether it can fail the test and not only warn
([ADR-009](../../adr/009-agent-first-failure-surfaces.md)), and that no rule rightly held is ever told of.

## Verification

- [ ] Red first: a test of each form is not a silent pass.
- [ ] Nothing is said of a base chain used twice, a `RULES` list, a rule held in a fixture or a parametrized one, one alive when
      the interpreter ends, or one lost to an exception raised before it is judged.
