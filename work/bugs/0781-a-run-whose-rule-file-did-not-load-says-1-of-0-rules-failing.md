# Bug 0781: a run whose rule file did not load says "1 of 0 rules failing"

## Status

- **State:** Draft
- **Severity:** Low. Wording: the run fails as it should, and its summary counts more failing rules than rules.
- **Origin:** build · [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 57, on
  the command's own tests
- **Reported:** 2026-12-18

## Symptom

A run of one rule file that raised while it loaded ends `✗ eess — 0 rules across 1 file · 1 of 0 rules failing ·
1 violation`. eess-ts's `check` ends the same way: the summary is the kernel's.

## Reproduction

The reproduction of [bug 0780](./fixed/0780-eess-check-words-a-python-rule-files-findings-as-eess-ts.md): its last line.

## Root cause

`eess_kernel::cli::Check::found` counts a rule file that failed to load as one failing rule (`failed_rules += 1`)
and contributes no rule to `rule_count`, and `Summary::line` writes the two as "N of M rules failing".

## Fix

Not designed: the summary says the rule file failed (`1 rule file not loaded`) apart from the rules that failed.

## Verification

- [ ] The reproduction's summary counts no more failing rules than rules
