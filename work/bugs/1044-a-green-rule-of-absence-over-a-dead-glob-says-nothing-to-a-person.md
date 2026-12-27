# Bug 1044: a green rule of absence over a dead glob says nothing to a person

## Status

- **State:** Draft
- **Severity:** Medium. No verdict is wrong by the family's rule, and the limit is stated; but the one case the limit is about, a misspelt folder under a rule of absence, is green at every door a person reads, while the engine holds the sentence that would show it.
- **Origin:** review · the enforcement review of pull request 464 (task 94 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), its should-fix 7. Input to a proposal for the report, not a defect of one line.
- **Reported:** 2026-12-26

## Symptom

`modules(p).that().reside_in("legcy/**").should().not_exist()`: the receipt holds
`deadGlob: reside_in("legcy/**") matches no file: … a segment is misspelt, or names what is not there`. `check()` is silent.
`eess check` names, of the rules that looked at something, the one that looked at least, and leaves this rule out on purpose
(`packages/py/tests/test_absence.py`, `test_a_green_absence_says_what_it_looked_through`): with two rules, one over
`legcy/**`, the summary names only the other. In the report a program reads, the rule's entry (`examined: 0, of: 9`) is the
same for a green absence and for a red one; only `summary` and `violations` tell them apart.

## Root cause

A note beside a verdict is said of what a rule rests on (task 42), and the kernel says "looked at" only of rules that
examined something, for one that examined nothing "is a finding, or is declared to". A rule of absence is declared to, so
nothing is said, and its dead glob is evidence no door prints.

## Fix

Not designed. A note that does not warn, beside the green, with the diagnosis the engine already holds: "`gone` selected
nothing: `legcy/**` matches no file". Whether every dialect says it is the proposal's question.

## Verification

- [ ] `eess check` over a rule of absence whose glob matches no file says the glob and its diagnosis after the summary, in the three formats.
