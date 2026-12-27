# Bug 0955: a waiver of a ledger rule is told to take an id

## Status

- **State:** Draft
- **Severity:** Low — advice that nobody can follow. The finding stays, so nothing passes.
- **Origin:** self-found · the review of task 82's presets in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its small finding 3
- **Reported:** 2026-12-23

## Symptom

A finished plan with an open box, and a comment that names the rule its finding carries:

```markdown
State: Done

<!-- eess-exclude ledger/silent-open-box: owed elsewhere -->

- [ ] one
```

`honestyAtClose(corpus)` still finds the box, and says of the comment:

```text
[eess] This rule ("that are open and belongs to a done item should carry a disposition token (…)") declares no id, so no exclusion comment can apply to it — a comment matches a violation
by rule id. … If one was meant for this rule, give the rule an id with .rule({ id: '<your-id>' }); directives naming other rules are not this rule's to honour.
```

The rule is inside the preset, so no author can give it an id.

## Root cause

The three rules of `honestyAtClose` have no id (`free`, in `honesty_at_close_receipt()` of `native/crates/eess-md-native/src/ledger.rs`), and the kernel gives a rule without one the advice that fits a rule of the
author's own (`say_no_id()` in `native/crates/eess-kernel-native/src/filters.rs`).

## Fix

From Python it is said otherwise already: "clear what it finds: it is a rule of honesty_at_close(), which no comment excludes" (`Words::of_preset`, for a host other than TypeScript).
In TypeScript the published sentence stands. It is in 8 places of `native/conformance/cases/gates/ledger.json`, which stock eess wrote, so the same sentence for TypeScript is a decided
answer that names this record: take the condition out of `honesty_at_close_receipt()`, and write those 8.

## Verification

- [x] From Python: `test_what_is_said_names_each_thing_as_python_writes_it`, its case "a waiver of a rule that is a preset's", in `packages/md/python/tests/test_md_words.py`.
- [ ] From TypeScript: `honestyAtClose` over the file above does not name `.rule(`.
