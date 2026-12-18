# Bug 0780: `eess check` words a Python rule file's findings as eess-ts's

## Status

- **State:** Draft
- **Severity:** Low. Wording: the finding is right and fails the run, but it names another tool and tells a
  Python author to write TypeScript.
- **Origin:** build · [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 57, on
  the command's own tests
- **Reported:** 2026-12-18

## Symptom

A Python rule file that raises while it loads, or holds no rules, is a finding of the file's, as it should be. The
finding's rule is `eess-ts: rule file`, and its fix speaks of eess-ts: of `export default [...]`, a preset's
`report: 'builders'`, or a `crossProject()` with the wrong number of `.side(...)` calls. None of these exists in
Python, where a rule file holds its rules in `RULES`.

## Reproduction

```sh
printf 'raise RuntimeError("not ready")\n' > rules.py
eess check rules.py
```

The report says `Rule: eess-ts: rule file`, and `Fix: … a crossProject() with the wrong number of .side(...) calls …`.
With `RULES = []` the fix says to check "this file's default export".

## Root cause

The kernel's run for `eess` (`native/crates/eess-seam/src/kernel/run.rs`) reads what a rule file threw with
eess-ts's `failure_or_violations` (`native/crates/eess-ts-native/src/rule_file_findings.rs`), whose rule name and
fixes are eess-ts's constants; the finding for a file that contributed no rules
(`eess_kernel::cli::rule_file_contributed_no_rules`) takes the tool's name but speaks of a default export.

## Fix

Not designed: the findings about a rule file take the command's name and its words, which for Python are task 43's
(the kernel's words in a Python run).

## Verification

- [ ] The reproduction's finding names `eess`, and its fix speaks of `RULES`
