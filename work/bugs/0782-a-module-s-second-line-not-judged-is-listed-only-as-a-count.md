# Bug 0782: a module's second line eess-py cannot judge is listed only as a count

## Status

- **State:** Draft
- **Severity:** Low. The rule fails, as it should; the reader learns of the second line only after fixing the first.
- **Origin:** review · the customer review of tasks 97, 56 and 57 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), its F5
- **Reported:** 2026-12-18

## Symptom

Two lines of one module that eess-py cannot judge under one rule (`__import__(NAME)` at line 193, an aliased `import_module(NAME)` at 195) are reported once: the report shows line 193 and "Reported 2 times in this run under this rule id and subject; listed once.", glued to the message with no full stop, and again at the end of the `Fix:` line. Line 195 appears nowhere.

## Root cause

The kernel's run dedupes configuration findings by rule id and subject (`dedupe_config_findings`, `native/crates/eess-kernel-native/src/dedupe.rs`), and an undecided cause is a configuration finding there.

## Fix

Not designed: a cause of a line keeps its line, or the deduped finding lists every line.

## Verification

- [ ] A test that reproduces the symptom is red, then green
