# Bug 1064: a baseline knows two findings of one text in one element as one

## Status

- **State:** Draft. Read from the code, not measured: no run of eess-ts shows it here.
- **Severity:** Medium. A false pass behind a baseline, if it is as read: a second finding that says what an accepted one says, of the same element, is held back as known. How often eess-ts's findings say the same of one element is not counted.
- **Origin:** the build of [plan 1063](../plans/completed/1063-a-baseline-for-rules-written-in-python.md), where the same reading was measured for eess-py and closed for the `eess` run
- **Reported:** 2026-12-27
- **Scope:** the family's baselines: eess-ts's `withBaseline()` and `eess-ts check --baseline`, and the kernel's `withBaseline()` of `@nielspeter/eess`.

## Symptom

By reading, not by a run. A baseline holds a hash of a finding's rule, element and message (`hash_violation`,
`native/crates/eess-kernel-native/src/baseline.rs`), with no file and no line, in a set: an entry is known or it is not.
Two findings of one rule with the same element and the same message have one hash. Where a method `OrderService.total`
is accepted with one call the rule forbids, and the message does not tell a second such call from the first, a second
call added later would be known.

For eess-py this was measured and is closed for `eess check --baseline`
([plan 1063](../plans/completed/1063-a-baseline-for-rules-written-in-python.md)): its findings name an element by its text, so
three accepted comments let a fourth through in another file.

## Root cause

The identity has no count and no place. eess-ts's elements are named by what they are, so the grain is one element;
whether its messages tell two findings of one element apart differs by condition, and was not read for each.

## Fix (not designed)

The `eess` run's baseline counts (`dialect::Identity::FileAndCount`): a hash is known as many times as the file holds it,
and eess-ts's file already has an entry for each finding. Whether eess-ts takes the count, and what that does to its
recorded answers, is a decision for the family.

## Verification

- [ ] First: measure it. One rule of eess-ts whose two findings in one element say the same, baselined with one, run with two.
