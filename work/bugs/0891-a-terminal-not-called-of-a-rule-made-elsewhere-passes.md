# Bug 0891: a terminal not called, of a rule made elsewhere, passes

## Status

- **State:** Draft
- **Severity:** High — a false green, and in the form eess-py's README shows it is one slip for every rule of the project.
- **Origin:** self-found · the review of [bug 0873](./fixed/0873-eess-py-says-nothing-of-a-rule-never-judged.md)'s fix, its F1
- **Reported:** 2026-12-22
- **Scope:** eess-py. In the JavaScript dialects it is part of [bug 0872](./0872-a-rule-whose-terminal-is-never-called-passes-its-test.md).

## Symptom

```python
@pytest.mark.parametrize("rule", rules_of(RULES), ids=repr)
def test_architecture(rule):
    rule.check  # and no parentheses: passes, over a RULES that holds a violation
```

The same for a rule from a fixture, a loop variable and a helper (`layer("app/**").check`). Where the rule is made in the
statement or the function itself, it is told of ([bug 0873](./fixed/0873-eess-py-says-nothing-of-a-rule-never-judged.md)).

ruff tells of `rule.check` on a line alone (B018, on by default in the 0.17.8 the review ran), and mypy of `assert rule.check`. mypy says
nothing of the first, nor ruff of the second. `eess check` judges all of `RULES` and has no terminal to forget.

## Root cause

[Bug 0873](./fixed/0873-eess-py-says-nothing-of-a-rule-never-judged.md)'s check asks where a step is written. Here none is.

## Fix

Not designed. **Tried and taken out:** the terminal itself asks, where it is looked up, whether its own text calls it
(`Terminals.__getattribute__`, which leaves each terminal's type as it is). It tells of all four forms. It also refuses right programs, for a
lookup that is not called is how Python asks whether a thing is there. Six were measured on 2026-12-22, and each raised:

- `held.check` in a `try` that catches `AttributeError` by a constant's name, or as `builtins.AttributeError`;
- in a `with` of the author's own that catches it;
- in a helper, where its caller catches it;
- in a loop over rules, to fail early where one is no rule;
- of an author's subclass whose `check` is a property.

A lookup in a `try` or a `pytest.raises` that names `AttributeError` could be told apart. The helper and the loop cannot: their text is the text of
the slip. What is left to weigh is a rule about where it stands (a test pytest or unittest runs, and nowhere else), or
a pytest hook, which knows the rules a parametrized test was given and sees at its end that none was judged.

**To be tried first:** a form with no terminal to forget. eess-py makes the test itself, `test_architecture = rules_test(RULES)`: one test
for each rule, named by its id, each of them judged by eess-py. What the author can forget is then the line, and pytest says that it ran no
test. The README's parametrized test gives way to it, and stays right for who wants their own. It accuses nobody, for it reads no text.

## Verification

- [x] Red test written: `packages/py/tests/test_never_judged.py`, the four forms, each a strict `xfail` that turns red the day it is mended.
- [x] The helper, the loop and a `try` that names `AttributeError` are held in the same file (`HELD`) as right programs.
- [ ] `rules_test(RULES)` tried under pytest: each rule a test of its own with its id, a violation fails its own test alone, an empty `RULES`
      fails, `-k` and `--lf` work, and the README's first pytest form is it.
