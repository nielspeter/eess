# Bug 0783: a line eess-py cannot judge is of kind `configuration` in JSON

## Status

- **State:** Draft
- **Severity:** Low. Routing: an agent that reads `kind` sends a fix of the code to the rule's author.
- **Origin:** review · the customer review of tasks 97, 56 and 57 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its F6
- **Reported:** 2026-12-18
- **Scope:** rooted in the kernel (`format_json.rs`, which makes every finding that bypasses the filters a `configuration`), so it is to be fixed there, for every host, not in eess-py alone: the audit of eess-py against the family (2026-12-18), recorded in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s section I.

## Symptom

In `--format json`, a cause on a line of the project's code (`what importlib.import_module imports is not known`, its `file` the module) is `"kind": "configuration"`, which the kernel's JSON contract (`packages/core/src/format-json.ts`) says is a finding the rule's author fixes, whose `file` is the rule file.

## Root cause

The kernel's JSON writer gives every finding that bypasses the filters the kind `configuration`; an undecided cause bypasses them. Not looked into whether eess-ts's undecided causes read the same.

## Fix

Not designed: an undecided cause is of a kind of its own, `undecided`, which the contract already allows.

## Verification

- [ ] A test that reproduces the symptom is red, then green
