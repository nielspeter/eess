# Bug 0891: a terminal not called, of a rule made elsewhere, passes

## Status

- **State:** Fixed — 2026-12-22, on `eess-py-rules-test`: the form the README shows has no terminal to forget. What a test written by
  hand can still forget is [bug 0872](../0872-a-rule-whose-terminal-is-never-called-passes-its-test.md)'s
- **Severity:** High — a false green, and in the form eess-py's README shows it is one slip for every rule of the project.
- **Origin:** self-found · the review of [bug 0873](./0873-eess-py-says-nothing-of-a-rule-never-judged.md)'s fix, its F1
- **Reported:** 2026-12-22
- **Scope:** eess-py. In the JavaScript dialects it is part of [bug 0872](../0872-a-rule-whose-terminal-is-never-called-passes-its-test.md).

## Symptom

```python
@pytest.mark.parametrize("rule", rules_of(RULES), ids=repr)
def test_architecture(rule):
    rule.check  # and no parentheses: passes, over a RULES that holds a violation
```

The same for a rule from a fixture, a loop variable and a helper (`layer("app/**").check`). Where the rule is made in the
statement or the function itself, it is told of ([bug 0873](./0873-eess-py-says-nothing-of-a-rule-never-judged.md)).

ruff tells of `rule.check` on a line alone (B018, on by default in the 0.17.8 the review ran), and mypy of `assert rule.check`. mypy says
nothing of the first, nor ruff of the second. `eess check` judges all of `RULES` and has no terminal to forget.

## Root cause

[Bug 0873](./0873-eess-py-says-nothing-of-a-rule-never-judged.md)'s check asks where a step is written. Here none is.

## Fix

A form with nothing to forget: `test_architecture = rules_test(RULES)`, in which eess-py makes the pytest test and judges
each rule itself. It is the README's first form now.

It is a function parametrized by pytest's own mark and given back, so pytest chooses, stops and reports it as it does any
test. Four things are not plain:

- **A call that leaves the test to nothing raises.** `rules_test(RULES)` inside a test, asserted, given a name the function never uses, or bare at the top
  of the file made a test that nothing ran, and passed (the adopter review's F1: `1 passed`, over a violation). It is
  [bug 0873](./0873-eess-py-says-nothing-of-a-rule-never-judged.md)'s question, asked by `rules_test` of its own call.
- **What fails a rule is all that pytest prints,** by `pytest.fail(report, pytrace=False)`, so pytest holds an exception of its own and not
  the `ArchRuleError`. A rule eess-py refuses printed 25 lines of eess-py's source before (F2). An engine's fault keeps its trace.
- **The function is placed on the line that wrote the test** (`code.replace`, as Hypothesis does). Without that a rule's warning, `--tb=line` and
  JUnit's `file` and `line` name eess-py's own file.
- `pytest` is imported where `rules_test` is called. eess-py does not depend on it, and its own rule
  (`py/stdlib-and-the-binding-only`) forbids it, so the line carries a waiver.

eess-ts has no form of this kind: `checkAll(rules)` gives one error for all, in a test its author writes, and is itself to
be called.

**Tried first, and taken out:** the terminal itself asks, where it is looked up, whether its own text calls it
(`Terminals.__getattribute__`, which leaves each terminal's type as it is). It tells of all four forms. It also refuses right programs, for a
lookup that is not called is how Python asks whether a thing is there. Six were measured on 2026-12-22, and each raised:

- `held.check` in a `try` that catches `AttributeError` by a constant's name, or as `builtins.AttributeError`;
- in a `with` of the author's own that catches it;
- in a helper, where its caller catches it;
- in a loop over rules, to fail early where one is no rule;
- of an author's subclass whose `check` is a property.

The helper and the loop have the text of the slip, so no reading of the text can tell them apart.

## What is left

- A test written by hand, with `rule.check` and no parentheses, passes as before, and so does one from a fixture, a loop or a
  helper. The README says it beside that form. It stays open in [bug 0872](../0872-a-rule-whose-terminal-is-never-called-passes-its-test.md), which asks the same for
  every dialect.
- **One right program is refused:** a test that calls `rules_test(RULES)` only to see that `RULES` is well formed. Its text is that of the slip.
  `rules_of(RULES)` is the form for it.
- **Not told of:** a name pytest does not collect (`architecture = rules_test(RULES)`), for a project chooses which it does, and `rules_test`
  imported under another name and called in a test. The README says which name to give.
- Two folders that each hold an `arch_rules.py`: [bug 0900](../0900-two-rule-files-of-one-name-in-one-pytest-run-judge-the-first-twice.md).

## Verification

- [x] Red test written first: `packages/py/tests/test_rules_test.py`, 16 of its 17 tests red without the form (a rule file that raises as it is
      loaded fails either way).
- [x] Each rule is a test of its own, named by its id, and a violation fails its own alone; the report of `check()` is all that is printed of it.
- [x] Six calls that leave the test to nothing fail on the author's line, and the right uses (a helper, a mark, over lines, in a dict, through
      `globals()`, a walrus, in a class, and eight more) are left alone.
- [x] An empty `RULES`, a function of none, a chain with no condition, a rule and no list, and a generator each fail the run (exit 2).
- [x] `-k`, `-x`, `--lf`, a node id and `--collect-only` choose the same tests, with the same outcome, as the form by hand.
- [x] By hand, on 2026-12-22: the same file of tests on Python 3.12 to 3.15 with pytest 9.2.0, and on pytest 7.4.4, 8.0.2 and 8.4.2; and
      under xdist (`-n 2`). CI runs 3.12 alone.
- [x] The four forms that still pass are strict `xfail`s in `packages/py/tests/test_never_judged.py`, which turn red the day one is mended.
