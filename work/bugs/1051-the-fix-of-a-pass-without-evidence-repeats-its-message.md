# Bug 1051: the `Fix:` of a pass without evidence repeats its message

## Status

- **State:** Draft
- **Severity:** Low. Words only: the finding is right, red and unsuppressable. Its `Fix:` line tells the reader nothing the message above it has not said, and is the longest line of the report.
- **Origin:** review · the adopter's review of pull request 460 (task 91 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), its small on the words "No waiver applies to this."
- **Reported:** 2026-12-26

## Symptom

A call of eess-crossvalidate's over a corpus that cites nothing, from Python (measured at 008c5eeb, from the installed
wheels: `scenario_citations_resolve(corpus(…), features(…), extract=…)` with an `extract` that answers `[]` of every line):

```
  Rule: emitter/pass-without-evidence

  this verdict reports success over zero examined units: the loop reached its assertion no times, so nothing was checked and the pass certifies nothing. Widen the selection, or — if the set is legitimately empty — declare it: expect_empty=True where it is called, or .expect_empty() on a rule. The declaration expires the day the subject appears, which is why it is not a mute button. Do not suppress this.
  Fix: this verdict reports success over zero examined units: the loop reached its assertion no times, so nothing was checked and the pass certifies nothing. Widen the selection, or — if the set is legitimately empty — declare it: expect_empty=True where it is called, or .expect_empty() on a rule. The declaration expires the day the subject appears, which is why it is not a mute button. Do not suppress this. No waiver applies to this.
```

The `Fix:` is the message again, word for word, and then one sentence more. Read at the end of that line, "No waiver
applies to this." looks like a leftover; the reviewer took it for one. "Do not suppress this." stands directly before it and
says nearly the same.

## Root cause

`native/crates/eess-kernel-native/src/emitter.rs` builds the finding's suggestion as its message and what the words say of a
finding nothing suppresses: `suggestion: Some(format!("{message} {}", words.unsuppressable()))`. For a Python author
`unsuppressable()` (`native/crates/eess-kernel-native/src/words.rs`) answers "No waiver applies to this.", a sentence that
was decided on purpose (the adopter's review of task 43 of the same plan: the ways that do not suppress were as many letters
as the advice before them). The sentence is right; what it is appended to is a copy of the message, where the other findings
that end on it have a remedy of their own before it.

## Fix

Not built. The suggestion says what to do and not the message again: the two ways the message names (widen the selection, or
declare the set empty), then the sentence. What TypeScript's
authors are told by the same finding was not measured here.

## Verification

- [ ] The `Fix:` of `emitter/pass-without-evidence` does not hold its message.
