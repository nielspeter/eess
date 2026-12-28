# Bug 1133: a refusal for a file eess could not read tells the author to fix the rule, which is right

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released; the sentence read at the sources.
- **Severity:** Medium. The run fails, as it must; what is false is the remedy, and an agent that follows it edits a rule that has no fault. [ADR-009](../../adr/009-agent-first-failure-surfaces.md) makes the remedy part of the product.
- **Origin:** inbound · the second Python adopter, which also has a Next.js site held with eess-ts, 2026-12-28, in the same report as [bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md)
- **Reported:** 2026-12-28

## Symptom

The refusal of [bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md) is of
a file eess could not read, by a rule that is written right. The command says:

```
walk/see is misconfigured in this rule file, so its rules enforced nothing in this run: eess-native declined rule "walk/see" (rule-kind-not-ported): the native view of …/labels.ts is not built: …
  Fix: Fix the call to walk/see in this rule file. This is a fault in how the rule was configured, not a finding about the code under test — editing the code cannot clear it.
```

Each sentence of the remedy is false here: the call has no fault, and an edit of the code (the comment) would clear it.

## Reproduction

[Bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md)'s, on 1.0.7.

## Root cause

`Command::misconfigured` (`native/crates/eess-kernel-native/src/rule_file.rs`) has one remedy for every refusal that
does not bring its own.

## Fix

Not built.

## Verification

- [ ] Red test written first, through the command: a rule refused for a file eess cannot read has a remedy that is true.
- [ ] A rule refused for its own fault keeps the words that say so.

Deferred: none
