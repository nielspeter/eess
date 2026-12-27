# Bug 0976: what a host throws that is no text is said as an empty message

## Status

- **State:** Draft. No false pass: the rule stops.
- **Severity:** Low: no host of eess's writes such an answer. One that did would send the rule's author nowhere.
- **Origin:** self-found · the enforcement review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 58
- **Reported:** 2026-12-23

## Symptom

A host answers the engine's call with `{"threw": null}` or `{"threw": 1}`. The rule is `{"judged": false, "threw": ""}`, and its author is told that something was thrown and not what.

## Root cause

`ask` (`native/crates/eess-kernel-native/src/recorded_rule.rs`) reads `threw.as_str().unwrap_or("")`. The schema (`native/conformance/eess-plan-1.schema.json`)
says that `threw` is a string, and nothing holds an answer to it. Every other malformed answer of a function's host is refused by name. The reading is the kernel's, so it is eess-ts's too.

## Fix

To refuse a `threw` that is no text by name, as `satisfy()` refuses a value it cannot read.

## Beside it, from the same review

Neither is a false pass, and neither is decided:

- **`examined` counts an element that a condition could not judge.** Four functions, and a condition that answers for each why it cannot judge it: `examined` is 4, beside
  the causes. The engine's own conditions count so too, and [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) speaks of what is selected alone.
- **`Answers` (`native/crates/eess-py-native/src/author.rs`) knows a function of the project by its place in memory**, and nothing in its type says that the project is borrowed as long as it lives. It is so: one
  is made for each rule, and the place is compared and never read.
