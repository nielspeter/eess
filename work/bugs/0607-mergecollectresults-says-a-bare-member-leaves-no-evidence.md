# Bug 0607: `mergeCollectResults` says a bare member leaves no evidence

## Status

- **State:** Draft — measured 2026-11-03 on `main` at 1a2c1817 against `packages/core/dist`; no red
  test yet.
- **Severity:** Low — a wrong docstring, not wrong behaviour. The merge fails closed. But the doc
  ships in the `.d.ts`, and it led an adopter to read a correct result as a defect.
- **Origin:** inbound · a consuming project, 2026-11-03.
- **Reported:** 2026-11-03

## Symptom

The docstring says a member with no evidence "poisons the merge … so the result carries no evidence
either and the emitter says so" (`packages/core/src/collect-result.ts:124-126`). Measured,
`mergeCollectResults([collectResult([], { examined: 5 }), []])`:

- returns a receipt: `hasEvidence` is `true` and `examined` is `0`;
- already carries `emitter/no-receipt`: the merge reports it, not the emitter;
- through `reportViolations` it prints that finding and throws `ArchRuleError`.

The adopter read `hasEvidence: true` as the merge accepting the bare member.

## Root cause

At the native cutover the stale docstring is at `packages/core/src/collect-result.ts` about line 138
('A member with no evidence poisons the merge'); the merge itself runs in eess-kernel-native
(`crates/eess-kernel-native/src/collect_result.rs` `merge_collect_results`, about line 85, which
reports the bare member as emitter/no-receipt). The test comment is now at
emitter-refuses-without-evidence.test.ts line 295.

The code comment at `packages/core/src/collect-result.ts` lines 135-139 at 8595143 says what the code does: the merge
reports the bare member itself rather than returning an evidence-free value for the emitter to catch.
The docstring above the function contradicts it, and has since the file was created: `git log -S`
puts both texts in the same commit, 4fa5e846 (PR #108).

The one test of a bare member (`packages/core/tests/emitter-refuses-without-evidence.test.ts:292`)
asserts only after `finishPreset`, so it passes under either design: it never reads the merged value
or its `examined`, and its comment repeats the stale "poisons" wording.

## Fix

Reword the bullet to what the merge does: a member with no evidence is reported as
`emitter/no-receipt` on a receipt with `examined: 0`, so the healthy members' counts cannot carry it.

## Verification

- [ ] The docstring states the measured behaviour.
- [ ] The test at `emitter-refuses-without-evidence.test.ts:292` reads the merged value itself:
      `emitter/no-receipt` and `examined: 0` before any emitter, and its comment is corrected.
- [ ] A changeset naming `@nielspeter/eess` (`.d.ts` text changes).
- [ ] `npm run validate` green.

Deferred: none
