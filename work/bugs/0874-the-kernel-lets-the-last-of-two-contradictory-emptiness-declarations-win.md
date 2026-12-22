# Bug 0874: the kernel lets the last of two contradictory emptiness declarations win

## Status

- **State:** Draft
- **Severity:** Medium — an honesty gap: a rule that declares its selection is never empty passes over an empty one,
  examined 0. The author wrote both declarations, so the pass is one of the two things asked for.
- **Origin:** self-found · the review of pull request #406, its F8
- **Reported:** 2026-12-22
- **Scope:** the kernel's own builder (`TerminalBuilder`), which eess-md, eess-mermaid and eess-gherkin stand on, and
  eess-py. eess-ts refuses it already.

## Symptom

Over a selection that matches nothing, on 2026-12-22:

| Written                           | eess-ts                  | eess-md            | eess-py            |
| --------------------------------- | ------------------------ | ------------------ | ------------------ |
| `.expectNonEmpty().expectEmpty()` | `TypeError` when written | passes, examined 0 | passes, examined 0 |
| `.expectEmpty().expectNonEmpty()` | `TypeError` when written | fails              | fails              |

A shared rule that declares `.expectNonEmpty()` and is taken further with `.expectEmpty()` loses its first declaration, and
nothing says so.

## Root cause

The last call wins, as documented (`packages/core/src/terminal-builder.ts`, `expectEmpty()`), and as the native kernel
reads a plan (`read_rule_steps` in `native/crates/eess-kernel-native/src/recorded_rule.rs`). eess-ts's own builder refuses either order
(`packages/ts/src/core/terminal-builder.ts`: "a contradiction and must fail at build time, not silently pick one"), held by
`packages/ts/tests/core/dead-selector-fails.test.ts` · `it('refuses both emptiness assertions on one rule, at build time')`.

## Fix

Not built. eess-ts's answer, for the family: a rule that holds both is refused, by the kernel where it reads the
plan and by each builder where it is written. For eess-md, eess-mermaid and eess-gherkin that is a break of what their
documentation says, so it waits for a major release or a decision; eess-py is not published, and can take it at once.

## Verification

- [ ] Red first, in each dialect: both orders are refused, naming the two declarations.
