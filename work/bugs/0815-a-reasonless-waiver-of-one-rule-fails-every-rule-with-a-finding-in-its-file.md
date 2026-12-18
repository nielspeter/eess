# Bug 0815: a reasonless waiver of one rule fails every rule with a finding in its file

## Status

- **State:** Draft — found building [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 44 (eess-py's
  waivers), measured through eess-py; the same code serves every dialect.
- **Severity:** Medium — a false red that names the wrong rule, and a remedy that misleads. Not a
  false green: the waiver still applies to the rule it names, and its own finding still fails that
  rule. But a second rule is failed for it, under its own id, and told to "Add a reason:
  `# eess-exclude <the second rule's id>: <why>`". Followed as written, that remedy turns the waiver
  into one of the second rule, which then waives the second rule's finding on the next line, and the
  first rule's finding comes back. An agent follows a remedy as it is written
  ([ADR-009](../../adr/009-agent-first-failure-surfaces.md) rule 2).
- **Origin:** self-found · building [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 44
- **Reported:** 2026-12-19

## Symptom

A file holds a waiver with no reason for one rule, and a finding of another rule. The other rule
gets an unsuppressable finding of its own, `This exclusion states no reason…`, on the waiver's line,
with the other rule's id in its element and its remedy.

## Reproduction

`app/a.py`:

```python
# eess-exclude app/no-stdlib
import os
try:
    pass
except Exception:
    pass
```

and two rules, `modules(project()).that().reside_in("app/**").should().not_import(stdlib()).rule(id="app/no-stdlib")`
and `except_handlers(project()).that().reside_in("app/**").should().not_be_silent().rule(id="app/quiet")`, run by
`eess check` from eess-py built on task 44's branch:

```text
Architecture Violation [3 of 3]

  Rule: app/quiet

  This exclusion states no reason, so nothing records why the rule is waived here — and it is silently suppressing a real finding.
  app/a.py:1 — app/quiet@…/app/a.py:1
  Fix: Add a reason: # eess-exclude app/quiet: <why>. …
```

`app/no-stdlib` gets the same finding, rightly ([1 of 3]); `app/quiet` gets its silent handler ([2 of 3]) and
this one, for a waiver that does not name it.

## Root cause

The parser's warning of a waiver with no reason carries the waiver's file and line, and its rule id
only inside its message. The filters keep every such warning of every file a rule's findings name,
for any rule that has an id (`native/crates/eess-kernel-native/src/filters.rs:790`), and
`undocumented_findings` makes each one a finding of the rule being filtered. Stock eess does the
same (`packages/core/src/execute-rule.ts` line 162 at 8595143), so eess-ts, eess-md and the others
behave so too, by reading; measured only through eess-py.

## Fix

Not decided. The likely one: the warning carries the ids it names, and a rule keeps only the
warnings of its own id, as the waivers themselves are matched (`waived`). Whether a reasonless
waiver of a rule that has no finding in the file should still be said, and by whom, is the
question to settle with it.

## Verification

- [ ] A red test through a dialect's public entry point: two rules, one reasonless waiver of the
      first, and the second's verdict holds no finding of that waiver.
