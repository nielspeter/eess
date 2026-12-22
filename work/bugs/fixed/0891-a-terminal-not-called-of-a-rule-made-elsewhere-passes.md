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
each rule itself. It is the README's first form now. It reads no text, so it accuses nobody.

It is a function parametrized by pytest's own mark and given back, so pytest chooses, stops and reports it as it does any
test. Two things are not plain:

- The function is placed on the line that wrote the test (`code.replace`). Without that a rule's warning names a line of eess-py's own,
  `--tb=line` one of pytest's, and each failure ends with "All traceback entries are hidden".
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
- The line itself can be written so that pytest makes no test of it: `rules_test(RULES)` given no name, or one that pytest does not
  collect. Alone in a run that is `no tests ran`, exit 5; beside other tests nothing says it. The README says which name to give.

## Verification

- [x] Red test written first: `packages/py/tests/test_rules_test.py`, 16 of its 17 tests red without the form (a rule file that raises as it is
      loaded fails either way).
- [x] Each rule is a test of its own, named by its id, and a violation fails its own alone, with the report of `check()` on the author's
      line and no line of eess-py's.
- [x] An empty `RULES`, a function of none, a chain with no condition, a rule and no list, and a generator each fail the run (exit 2).
- [x] `-k`, `-x`, `--lf`, a node id and `--collect-only` choose the same tests, with the same outcome, as the form by hand.
- [x] By hand, on 2026-12-22: the same under pytest 7.4.4, 8.0.2, 8.4.2 and 9.2.0, and under xdist (`-n 2`).
- [x] The four forms that still pass are strict `xfail`s in `packages/py/tests/test_never_judged.py`, which turn red the day one is mended.
