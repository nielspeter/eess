# Bug 0872: a rule whose terminal is never called passes its test

## Status

- **State:** Draft
- **Severity:** Medium — a green test that judged nothing, and nothing says so. It takes the author's omission, and a rule
  file run by `eess check` or `eess-ts check` has no terminal to forget.
- **Origin:** self-found · [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 60
- **Reported:** 2026-12-22
- **Scope:** every dialect, in every test runner: a question for the family, not for eess-py alone.

## Symptom

A test that writes a rule and stops before its terminal passes, whatever the rule would find:

```python
def test_no_stdlib():
    modules(project()).should().not_import(stdlib())  # no .check()
```

Measured on 2026-12-22: under pytest, `1 passed`, where the same line with `.check()` fails; under Vitest,
`modules(p).should().notImportFrom('**')` in an `it()` passes, where the same with `.check()` fails. mypy `--strict`,
pyright and TypeScript say nothing of either, for a call's result may be left unused.

eess-py's nearest form, `assert modules(p)….should().not_import(stdlib())`, passed too, and is refused now: a chain has
no truth value (`Chain.__bool__`, [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 60).

## Root cause

A rule is a value, judged only where a terminal is called. No runner knows that a value was a rule.

## Fix

Not designed. What was looked at: a warning when a rule is let go unjudged cannot tell a forgotten rule from a step
of a longer chain, or from a rule held in `RULES`; pyright's `reportUnusedCallResult` and a lint rule of the adopter's
see the line, and eess ships neither. In both hosts a rule held in a list and judged by one parametrized test
(`rules_of(RULES)` in eess-py's README) leaves no terminal to forget.

## Verification

- [ ] A design is chosen for the family, or the limit is said in each dialect's guide beside its first example of a test.
