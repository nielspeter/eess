# Bug 0780: `eess check` words a Python rule file's findings as eess-ts's

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-preview-4`: `eess check` words what a rule file threw in Python.
- **Severity:** Medium (raised from Low by the enforcement review of tasks 97, 56 and 57): the `Fix:` line is what an agent
  acts on ([ADR-008](../../../adr/008-caller-owns-reporting.md)), and it sent a Python author to TypeScript; an engine's fault on one rule was worded as the rule file's.
- **Origin:** build · [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 57, on
  the command's own tests
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-18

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

The kernel's run for `eess` reads what a Python rule file threw in Python's words
(`eess_py_native::words::rule_file_findings`, `native/crates/eess-py-native/src/words.rs`): the rule is
`eess: rule file`; a file that did not load or did not give its rules says so and is the file's to fix; a rule
refused by name says what is refused; and an engine's fault on one rule says it is eess's, and that the file's other
rules were judged. `eess check` sends a fault as such, and an empty `RULES` as a refusal of the file's, so no
finding about a Python rule file comes from eess-ts's words. Every answer of eess-py, and these findings, are held
to name no step by its TypeScript spelling (`eess-seam`'s `what_eess_py_says_names_no_typescript_spelling`).

## Verification

- [x] The reproduction's finding names `eess`, and its fix speaks of `RULES` (`packages/py/tests/test_cli.py`)
