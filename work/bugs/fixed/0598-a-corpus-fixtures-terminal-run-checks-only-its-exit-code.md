# Bug 0598: a corpus fixture's terminal run checks only its exit code

## Status

- **State:** Fixed — 2026-12-09. Already fixed before 8595143: gateCorpusAcceptedDenominatorEmpty
  and corpusSabotage run check-corpus once, with --format json, asserting the rule id; the terminal
  run that checked only its exit code was removed when both exits came to read one verdict (8f3569e,
  PR #344, [bug 0548](./0548-check-corpus-exits-on-a-second-list.md)'s fix).
- **Severity:** Low — the JSON run already asserts the finding; the terminal run could pass on
  another finding's exit code.
- **Origin:** self-found · enforcement review, 2026-11-01.
- **Reported:** 2026-11-01
- **Origin, as the board's row said it:** self-found · enforcement review of [bug 0597](./0597-the-accepted-denominator-fixture-assumes-one-accepted-proposal.md)'s fix (from the board's row, 2026-12-23)

## Symptom

`gateCorpusAcceptedDenominatorEmpty` (`scripts/check-nonvacuity.mjs`) runs `check-corpus.mjs`
twice: with `--format json`, where it asserts the finding by its rule id, and in the terminal form
CI uses, where it asserts only exit code 1. Demoting the accepted rulings also makes the board's
Ruling column disagree with the files, so `corpus/proposal-board-ruling-drift` fires too. Measured
with the guard removed (2026-11-01): the terminal run still exits 1, on that other finding. So the
terminal half proves the gate exits non-zero, not that the terminal output reports this finding.

## Fix

Not designed. The direction: the terminal run also asserts the finding's rule id or message in its
output. The shared helper `corpusSabotage` (`scripts/check-nonvacuity.mjs:3912`) checks the
terminal run the same way, by exit code only, so its rows share the gap; whether to fix them
together is the fix's decision.

## Verification

- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ With the guard removed, the terminal half of the row fails
      on its own.
- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ `npm run validate` green.

Deferred: none
