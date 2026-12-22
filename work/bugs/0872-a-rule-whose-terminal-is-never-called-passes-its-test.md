# Bug 0872: a rule whose terminal is never called passes its test

## Status

- **State:** Draft
- **Severity:** High — a false green: the test passes over the drift its rule finds, and nothing says that it judged
  nothing. That it takes the author's omission is how likely it is, which the scale does not weigh. A rule file run by
  `eess check` or `eess-ts check` has no terminal to forget.
- **Origin:** self-found · [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 60
- **Reported:** 2026-12-22
- **Scope:** every dialect, in every test runner: a question for the family. What Python can do that JavaScript cannot is
  [bug 0873](./0873-eess-py-says-nothing-of-a-rule-never-judged.md), eess-py's own part.

## Symptom

A test that writes a rule and stops before its terminal passes, whatever the rule would find:

```python
def test_no_stdlib():
    modules(project()).should().not_import(stdlib())  # no .check()
```

Measured on 2026-12-22: under pytest, `1 passed`, where the same line with `.check()` fails; under Vitest,
`modules(p).should().notImportFrom('**')` in an `it()` passes, where the same with `.check()` fails. TypeScript says
nothing of it, for a call's result may be left unused. The forms in eess-py, each run by the review of pull request #406
over a rule that has a violation:

| Form                          | pytest                            | mypy `--strict` | pyright |
| ----------------------------- | --------------------------------- | --------------- | ------- |
| `rule` alone, no terminal     | passes                            | silent          | silent  |
| `rule.check`, no parentheses  | passes                            | silent          | warning |
| `assert rule.check`           | passes                            | error           | silent  |
| `return rule`                 | passes, with pytest's own warning | silent          | silent  |
| `assert rule`, for comparison | fails: a rule has no truth value  | silent          | error   |

The last passed too, until [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 60 (`Chain.__bool__`).

## Root cause

A rule is a value, judged only where a terminal is called. No runner knows that a value was a rule.

## Fix

Not designed for the family. Python can tell a forgotten rule, as it does a coroutine never awaited: an object is told
when it is let go ([bug 0873](./0873-eess-py-says-nothing-of-a-rule-never-judged.md)). JavaScript has no equal: a `FinalizationRegistry`
is called at no promised time, and not at all where the process ends first. What is left for it: a lint rule that sees an
unused result, which eess does not ship, and the form that has no terminal to forget, a list of rules that `eess-ts check`
or one parametrized test judges (in eess-py's README, `rules_of(RULES)`).

## Verification

- [ ] A design is chosen for the JavaScript dialects, or the limit is said in each one's guide beside its first example of a test.
