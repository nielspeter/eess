# Bug 0484: `corpus/state-present` picks records by a path prefix, not a glob

## Status

- **State:** Fixed — 2026-12-09. Already fixed before 8595143: `corpus/state-present` selects with
  `liveRecordIn` (`resideInFolder(lane.roots[0])` with the done folders and board files negated,
  `scripts/check-corpus.mjs` about line 441), the record's own fix; the `startsWith` prefix
  predicate was removed by 7ef7a1d ([plan
  0457](../../plans/completed/0457-a-rule-limited-to-the-documents-the-caller-chooses.md), #245).
- **Severity:** Low — fails closed (zero examined reds), but the finding cannot name the cause.
- **Origin:** self-found · [plan 0469](../../plans/completed/0469-havefield-a-document-has-a-value.md)'s review, 2026-10-18.
- **Reported:** 2026-10-18

## Symptom

`corpus/state-present` (`scripts/check-corpus.mjs:336`) selects live records with an opaque
`satisfy()` predicate that tests `d.relPath.startsWith(lane.roots[0].replace(/\*\*$/, ''))`. A
predicate that declares no globs is opaque to the dead-selector diagnosis, so if a lane's root
changes, the rule reds as "examined zero units" without naming the glob that matched nothing.

## Fix

Select with `resideInFolder` over the lane's root glob (and its done folders negated), so the kernel
can diagnose a dead glob.

## Verification

- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ Red first: with a lane root renamed, the finding names no
      glob
- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ Green: the finding names the lane's root glob

Deferred: none
