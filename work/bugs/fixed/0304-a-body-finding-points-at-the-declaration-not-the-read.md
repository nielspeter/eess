# Bug 0304: a class or function body finding points at the declaration, not at the offending expression

## Status

- **State:** Fixed — 2026-12-09, in the native release: a class or function body finding
  (`notContain`, `useInsteadOf` and the `no…` body conditions) carries the line its message names,
  the matching node's, while its `element` stays the class or function, as the module variant always
  did (eess-ts-native's `eval_rest.rs` and `fn_eval.rs`). A single-line waiver above the class or
  function no longer covers such a finding; a baseline keys a body finding by its identity, not its
  line, and is not affected. Changeset `native-fixes-copied-stock-bugs`, marked **Breaking**;
  [Migrating to 1.0](../../../docs/migrating-to-1.0.md) says what a user moves. Reproduced, and
  pinned by KNOWN-GAP tests, now FIXED.
- **Severity:** Medium — an honesty gap in the location a finding claims. The
  message names the right line; the finding's `line` field, which is what an editor,
  a GitHub annotation or an agent opens, names the declaration.
- **Origin:** found by review of
  [0297](./0297-no-process-env-reads-one-spelling-of-an-environment-read.md), and
  measured then.
- **Reported:** 2026-09-14

## Symptom

One file, one `process.env` read in a class method (line 4), one in a function
(line 9), one at top level (line 11):

| rule                     | finding `line`       | message                    |
| ------------------------ | -------------------- | -------------------------- |
| `noProcessEnv()`         | **1** — the class    | `… at line 4`              |
| `functionNoProcessEnv()` | **7** — the function | `… at line 9`              |
| `moduleNoProcessEnv()`   | 4, 9, 11 — the reads | `… at line 4` / `9` / `11` |

## Root cause

At the native cutover the body finding takes the subject's line in eess-ts-native
(`crates/eess-ts-native/src/eval_rest.rs` about line 1905, `fn_eval.rs` about line 1106,
`eval/judge.rs` about line 1594), as stock; `packages/ts/src/conditions/body-analysis.ts` and
`body-analysis-function.ts` are calls into the engine.

`classNotContain` builds the finding with `createViolation(cls, …)` and the message
with the matching node's line (`packages/ts/src/conditions/body-analysis.ts` lines 59-61 at 8595143),
so the location is the class while the text is the read. The function variant,
`packages/ts/src/conditions/body-analysis-function.ts`, anchors at the function the
same way. The module variant anchors at the node.

Nothing documents whether a finding's `line` means the subject or the offence; the
module variant chose the offence.

## Fix

Anchor the finding's `line` at the matching node while `element` stays the subject.
Check first what else reads `line`: exclusion-comment placement and baseline identity
are not measured here.

## Verification

- [x] KNOWN-GAP tests pin today's behaviour —
      `packages/ts/tests/conditions/a-body-finding-points-at-the-declaration.test.ts` ·
      `it('KNOWN GAP — a class body finding is anchored at the class, while its message names the read')`
      and `it('KNOWN GAP — a function body finding is anchored at the function, while its message names the read')`.
      _Done-otherwise:_ inverted with the fix, now
      `it('FIXED — a class body finding is anchored at the read its message names')` and
      `it('FIXED — a function body finding is anchored at the read its message names')`.
- [x] `it('CONTROL — a module finding is anchored at the read')`
- [x] what reads `line` measured, then the fix, KNOWN-GAP tests inverted. _Done:_ an exclusion
      comment reads it (a single-line waiver covers the next line), so eess's tests whose waiver sat
      above the class or function put it above the read
      (`packages/ts/tests/core/exclusion-comments-reach-every-condition.test.ts`, the e2e fixture
      `packages/ts/tests/fixtures/exclusion-e2e/src/excluded-single.ts`); a baseline does not (it
      keys a body finding by its identity); the tests that pinned the declaration's line expect the
      read's (`packages/ts/tests/native-unbuilt-matcher.test.ts`,
      `packages/ts/tests/rules/functions-collects-class-members-and-wrapped-functions.test.ts`).
- [x] `npm run validate` green. _Done-otherwise:_ every `check:` gate of `validate` and
      `format:check` exit 0 on the tree with the fix, and the eess-ts suite's tests of this bug
      pass.

Deferred: none.
