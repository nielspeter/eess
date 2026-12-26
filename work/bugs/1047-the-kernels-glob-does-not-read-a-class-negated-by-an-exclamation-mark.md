# Bug 1047: the kernel's glob does not read a class negated by an exclamation mark

## Status

- **State:** Draft
- **Severity:** Low. Measured once, by the review, through eess-py: a filter written `[!_]*` leaves out other files than its author meant, which a rule of absence turns into fewer files looked through. `[^_]*` is read as picomatch reads it.
- **Origin:** review · the second look of the enforcement review of pull request 464 (task 94 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)), a small finding
- **Reported:** 2026-12-26

## Symptom

`reside_in("app/**").do_not_reside_in("app/**/[!_]*")` left out only `_private.py`, where
`do_not_reside_in("app/**/[^_]*")` left out all but it. picomatch reads both `[!…]` and `[^…]` as a class that is none of
its characters.

## Root cause

Not looked into: the kernel's `Glob` (`native/crates/eess-kernel-native/src/glob.rs`) appears to read the `!` in a class
as one of its characters. The reference evaluator of eess-py reads both as a negation (`glob_body`,
`native/conformance/record/py/rules.py`), so a recorded rule with `[!…]` would differ; none holds one.

## Fix

Not built. Decide by picomatch 4.0.4's own answer, record it among the kernel's glob shapes
(`native/crates/eess-kernel-native/tests/picomatch_pool/`), and read it so.

## Verification

- [ ] The recorded shapes hold `[!a]` and `[^a]` with picomatch's answers, and the kernel gives them.
