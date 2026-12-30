# Bug 0872: a rule whose terminal is never called passes its test

## Status

- **State:** Draft
- **Severity:** High — a false green: the test passes over the drift its rule finds, and nothing says that it judged
  nothing. That it takes the author's omission is how likely it is, which the scale does not weigh. A rule file run by
  `eess check` or `eess-ts check` has no terminal to forget.
- **Origin:** self-found · [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 60
- **Reported:** 2026-12-22
- **Scope:** every dialect, in every test runner: a question for the family. What Python can do that JavaScript cannot is
  [bug 0873](./fixed/0873-eess-py-says-nothing-of-a-rule-never-judged.md), eess-py's own part.

## Symptom

A test that writes a rule and stops before its terminal passes, whatever the rule would find:

```python
def test_no_stdlib():
    modules(project()).should().not_import(stdlib())  # no .check()
```

Measured on 2026-12-22: under pytest, `1 passed`, where the same line with `.check()` fails; under Vitest,
`modules(p).should().notImportFrom('**')` in an `it()` passes, where the same with `.check()` fails. TypeScript says
nothing of it, for a call's result may be left unused. The forms in eess-py, each run by the review of pull request #406
over a rule that has a violation, before [bug 0873](./fixed/0873-eess-py-says-nothing-of-a-rule-never-judged.md):

| Form                          | pytest                            | mypy `--strict` | pyright |
| ----------------------------- | --------------------------------- | --------------- | ------- |
| `rule` alone, no terminal     | passes                            | silent          | silent  |
| `rule.check`, no parentheses  | passes                            | silent          | warning |
| `assert rule.check`           | passes                            | error           | silent  |
| `return rule`                 | passes, with pytest's own warning | silent          | silent  |
| `assert rule`, for comparison | fails: a rule has no truth value  | silent          | error   |

The last passed too, until [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 60 (`Chain.__bool__`).

**Added 2026-12-30: a rule file has the same hole, where the rule is not in what the file exports.** The Severity line above says that a rule file run by
`eess-ts check` "has no terminal to forget". It has a list to forget. On `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, from npm), a file whose first statement is
`functions(p).should().notContain(call('exec')).rule({ id: 'not in the array', because: 'x' })` and whose `export default [ … ]` leaves it out: the
summary counts the rules of the array, and nothing names the one that is judged by nobody. eess-py 1.1.2 (`eess` 1.2.0, from PyPI) refuses the same file: "TypeError: this rule is never
judged, so it can never fail: end it with `.check()`, or put it in the `RULES` that `eess check` judges", with the line of the statement. A rule bound to a name and
left out is silent there too, which is [bug 1002](./1002-a-rule-bound-to-a-name-and-left-out-of-rules-is-never-judged.md).

## Root cause

A rule is a value, judged only where a terminal is called. No runner knows that a value was a rule.

## Fix

Not designed for the family. In eess-py it is fixed where the text decides it
([bug 0873](./fixed/0873-eess-py-says-nothing-of-a-rule-never-judged.md)): a step asks the line it is written on whether anything can take the
rule, and raises where nothing can. A step in JavaScript can ask that too, by the position in an `Error`'s stack and TypeScript's
parser over the file, at the price of a stack for each step; not measured. A warning when the rule is let go has no
equal there: a `FinalizationRegistry` is called at no promised time, and not at all where the process ends first. A
lint rule sees an unused result, and eess ships none. The form with no terminal to forget is a rule file that `eess-ts check` or
`eess check` judges, and in pytest `rules_test(RULES)`, by which eess-py makes the test of each rule itself
([bug 0891](./fixed/0891-a-terminal-not-called-of-a-rule-made-elsewhere-passes.md)). Vitest would take one too, a function that calls `test()` for each rule. eess-ts has none:
`checkAll(rules)` gives one error for all of them, and has to be called.

In eess-py one form is left, for its text is that of a right program (the same record has the measurement): `rule.check` without its
parentheses, of a rule made elsewhere, as in a parametrized test written by hand, where it silences every rule at once.
`packages/py/tests/test_never_judged.py` holds it in four strict `xfail`s.

What no design here reaches: a rule handed to a function or a list, and judged by nobody.

Until this is ruled, the family differs: the same slip is red in Python and green in eess-ts. When it is, the clause belongs in
[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md), for it is a rule for every host: _a host refuses a rule that its own text leaves to nothing_. Today it
stands in a bug's record alone.

## Verification

- [ ] A design is chosen for the JavaScript dialects, or the limit is said in each one's guide beside its first example of a test.
