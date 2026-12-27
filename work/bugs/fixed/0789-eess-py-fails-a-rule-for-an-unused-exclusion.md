# Bug 0789: eess-py fails a rule for an unused exclusion, which passes in every other dialect

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-align-1`: eess-py's own finding is deleted; an unused
  `.excluding()` is the kernel's notice, as in every dialect.
- **Severity:** Medium. One rule, two verdicts across the family: the same `.excluding()` that waives nothing
  passed with a notice in eess-ts, eess-md, eess-gherkin and eess-mermaid, and failed in eess-py.
- **Origin:** self-found · the audit of eess-py against the family of 2026-12-18 (its item 7)
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-18

## Symptom

```python
modules(project()).that().reside_in("app/b.py").should().not_import(stdlib()).excluding("app/gone.py").check()
```

raised an unsuppressable finding, "this rule's .excluding('app/gone.py') matches no finding, so it waives nothing",
beside the kernel's notice, "[eess] Unused exclusion 'app/gone.py' in rule 'unnamed'. It matched zero violations".

## Reproduction

`native/crates/eess-py-native/src/judge.rs`'s `the_terminals_are_the_kernels_with_the_rules_exclusions` (an unused
exclusion beside a used one: the notice, no throw, nothing handed back), and `packages/py/tests/test_terminals.py`'s
and `test_cli.py`'s tests of an unused exclusion. On the branch before the fix all three are red.

## Root cause

`judge::terminal_answer` added a configuration finding for each exclusion no finding's element, file or message
equalled, on top of the kernel's filters, which already note it (`filters.rs`, `exclude`). It came from the customer
review of tasks 97, 56 and 57 (its F3), which asked for it because the builder's docstring promised it: the
docstring was wrong, not the kernel. It also matched by equality alone, so a pattern (task 80) that matches would
have been called stale.

## Fix

The finding is deleted; the kernel's filters say what they say in every dialect. The kernel's notice is warned by a Python
terminal (`ArchWarning`), which pytest's warnings summary shows beside a passing test, where it hides stderr: written
to stderr, the notice that took the finding's place went unseen in pytest (the enforcement review's F1, measured).
`.warn()`'s report, written the same way, is warned too. `eess check` writes the kernel's notice as every dialect's
command line does. The builder's docstring (from
`native/api/eess-py.json`) and the README say what the kernel does. Whether an unused exclusion should fail is
[ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)'s question (Proposed),
for every dialect in the kernel's filters, recorded in
[plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s Out of scope.

## Verification

- [x] Red test written first: the three tests above, red on the branch before the fix.
- [x] The review's F1, red first: `test_terminals.py`'s `test_an_unused_exclusion_is_shown_beside_a_passing_pytest_test`
      (a pytest run of a passing rule shows the notice), red on the branch's runtime before it.
- [x] A sabotage row: "terminal: an unused exclusion noted nowhere" (`tests/sabotage.py`), red; the row that held the
      deleted finding ("runs: terminal: a stale exclusion passed") goes with it.

Deferred: none.
