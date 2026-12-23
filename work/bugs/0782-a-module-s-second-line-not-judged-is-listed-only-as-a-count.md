# Bug 0782: a module's second line eess-py cannot judge is listed only as a count

## Status

- **State:** Draft
- **Severity:** Medium (Low until 2026-12-22). The rule fails, as it should, but the report leaves findings out, and may say of
  two that differ that one is a repeat of the other. The adopter's review of task 43 measured both, below.
- **Origin:** review · the customer review of tasks 97, 56 and 57 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), its F5
- **Reported:** 2026-12-18

## Symptom

Two lines of one module that eess-py cannot judge under one rule (`__import__(NAME)` at line 193, an aliased `import_module(NAME)` at 195) are reported once: the report shows line 193 and "Reported 2 times in this run under this rule id and subject; listed once.", glued to the message with no full stop, and again at the end of the `Fix:` line. Line 195 appears nowhere.

**What the adopter's review of task 43 found** (2026-12-22):

- `import yaml`, `import toml` and `import redis` in one module, none of them installed: `eess check` and `--format json` show one
  finding, and `.check()` under pytest shows three. Clearing them took three failing runs.
- The note has no full stop before it, and is there twice: "holds `yaml` Reported 3 times in this run under this rule id and
  subject; listed once."
- It can be false. For `have_decorator("functools.cachd")` "Reported 2 times" folds two findings that differ, the misspelt name and
  "examined zero units"; the second shows only once the first is dealt with.

## Root cause

The kernel's run dedupes configuration findings by rule id and subject (`dedupe_config_findings`, `native/crates/eess-kernel-native/src/dedupe.rs`), and an undecided cause is a configuration finding there.

## Fix

Not designed: a cause of a line keeps its line, or the deduped finding lists every line.

## Verification

- [ ] A test that reproduces the symptom is red, then green
