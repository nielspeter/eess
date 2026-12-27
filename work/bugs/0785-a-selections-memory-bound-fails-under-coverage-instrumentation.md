# Bug 0785: a selection's memory bound fails under coverage instrumentation

## Status

- **State:** Draft
- **Severity:** Low. A gate goes red on code no change touched; nothing about eess's verdicts is wrong.
- **Origin:** self-found · the gates of tasks 97, 56 and 57 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), on a fresh clone
- **Reported:** 2026-12-18

## Symptom

`code-coverage/run.sh tests` stopped on `eess-ts-native`'s `select_memory` test,
`a_selection_s_views_are_written_as_text_not_built_as_values`: "the selection climbed 263416 kB for an answer of
32643 kB", 8.1 times the answer, where the test allows 8. The same test passed under the same run on the same
machine an hour before, and the change under test touched no eess-ts code.

## Root cause

Not looked into. The bound is measured as resident memory, and the coverage build is instrumented; the test's own
comment measured 3.8 times uninstrumented, so the instrumented build sits at the bound.

## Fix

Not designed: the bound read from the build it runs in, or the test left out of the instrumented run, or the
selection's peak lowered; which is a decision for whoever owns the ratchet.

## Verification

- [ ] The coverage run on a clean target passes the test in each of several runs
