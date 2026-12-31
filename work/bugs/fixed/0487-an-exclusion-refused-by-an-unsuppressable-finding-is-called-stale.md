# Bug 0487: an exclusion refused by an unsuppressable finding is called stale

## Status

- **State:** Fixed, 2026-12-29, on `a-stale-exclusion-is-an-error`, with [bug 1124](./1124-a-stale-exclusion-never-fails-a-rule-even-one-that-declares-all-excluded.md): a rule that holds a finding
  nothing may suppress did not judge, and says nothing of its exclusions ([ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 1), so none is called stale.
  Recorded 2026-10-18 from PR #243's enforcement review.
- **Severity:** Low — the finding still fails the build; the warning beside it sends the author the
  wrong way.
- **Origin:** self-found · PR #243's review, 2026-10-18.
- **Reported:** 2026-10-18 · **Fixed:** 2026-12-29

## Symptom

At the native cutover both warnings are eess-kernel-native
(`crates/eess-kernel-native/src/filters.rs`, about lines 461-464): the 'cannot be excluded' branch
exists for eess-ts's path, but the eess-md path still prints 'Unused exclusion … may be stale';
execute-rule.ts (line 89) and its eess-ts copy are gone.

`.excluding('<pattern>')` that names a finding carrying `bypassFilters` is refused, correctly, but the
rule also prints `[eess] Unused exclusion '<pattern>' … It matched zero violations — it may be stale
after a rename.` (`packages/core/src/execute-rule.ts` line 89 at 8595143, and its eess-ts copy at
`packages/ts/src/core/execute-rule.ts` line 214 at 8595143). The exclusion did match; it was refused. An author told
it is stale renames or deletes it and learns nothing about why the finding stays.

## Fix

The note is gone, and the finding in its place is not made where the rule holds a finding nothing may suppress: what the rule left
unread may be what the entry is for. The author is told of the cause alone, whose `Fix:` line is the one to follow. eess-ts adds,
as it did, that the exclusion was refused.

## Verification

- [x] Red first, dropped on purpose: the "stale" note was not shown red by a test of its own. The recorded answers hold it: 25 of
      eess-md's host cases have it beside a predicate's cause, and each is decided without it under
      [bug 1124](./1124-a-stale-exclusion-never-fails-a-rule-even-one-that-declares-all-excluded.md).
- [x] Green, done otherwise: `a_rule_that_did_not_judge_says_nothing_of_its_list` in `native/crates/eess-kernel-native/src/filters.rs`, in both
      copies of the filters. That the kernel's copy, too, says the exclusion was refused is
      [bug 0907](../0907-the-kernels-filters-leave-out-two-notices-of-a-broad-exclusion.md)'s first row.

Deferred: none
