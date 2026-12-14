# Bug 0718: the kernel's trim_grown leaves its invariant to each caller

## Status

- **State:** Draft — found by the architect review of [bug 0701](./fixed/0701-the-links-kept-parses-are-insert-only-by-comment-not-by-type.md)'s fix, 2026-12-14.
- **Severity:** Low — both callers hold it today; a third that does not would keep its map over its
  memory bound, silently.
- **Origin:** self-found · architect review of [bug 0701](./fixed/0701-the-links-kept-parses-are-insert-only-by-comment-not-by-type.md) (2026-12-14).
- **Reported:** 2026-12-14

## Symptom

None today. `Arrivals::trim_grown` (`native/crates/eess-kernel-native/src/bounded.rs:65`) is correct only
for a map its owner grows and never replaces into. eess-md holds that by a type ([bug 0701](./fixed/0701-the-links-kept-parses-are-insert-only-by-comment-not-by-type.md),
`KeptParses`); eess-ts's held files ([bug 0703](./fixed/0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md), `HeldFiles`) by a flag that forces a whole walk
after a replacement.

## Fix

A kernel-owned bounded map (its map and its `Arrivals`, offering a keep, a replace that marks it for a
whole walk, and the trim), which both dialects use.

## Verification

- [ ] Both dialects keep through it; nothing outside it removes or replaces an entry.

Deferred: none
