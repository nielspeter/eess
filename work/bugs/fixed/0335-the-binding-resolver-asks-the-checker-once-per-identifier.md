# Bug 0335: the binding resolver asks the checker once per identifier, and memoizes nothing

## Status

- **State:** Fixed — 2026-12-09. Obsolete at the native cutover: names are resolved from oxc scopes
  built once per file read and shared by every rule, with no checker call per identifier
  (crates/eess-ts-native/src/reader.rs `global_name`, about line 1077);
  packages/ts/src/helpers/global-binding.ts and core/module-edges.ts are gone.
- **Severity:** Medium — **no wrong verdict; a cost that can make a check worth switching off.**
  Measured over this repository's five shipped security rules on 270 source files:
  **83,764 `getSymbol()` calls against 17,142 distinct nodes** — 4.9x across rules, 1.41x inside one
  cold rule — and a `WeakMap` memo served 100% of a second pass. The steady-state cost is the
  checker, not the walk: the pre-change matcher is ~24ms, adding `SyntaxKind.Identifier` costs ~1ms
  because the walk is already shared, and `functionNoConsole` is ~100ms.
- **Origin:** the architecture review of PR #148, 2026-09-20, which measured the repeat work and
  named [ADR-007](../../../adr/007-isolate-ast-engine-boundary.md) Rule 2 beside it.
- **Reported:** 2026-09-20

## Symptom

`globalChainOf` (`packages/ts/src/helpers/global-binding.ts` line 59 at 8595143 (deleted at the native cutover; now `proto/eess-native/crates/eess-ts-native/src/project.rs`)) calls `root.getSymbol()` on every
candidate identifier, per rule, with no memo. Five rules over one file resolve the same identifiers
five times. The package already records this exact finding for a different reader:
`packages/ts/src/core/module-edges.ts` line 241 at 8595143 (deleted at the native cutover; now `proto/eess-native/crates/eess-ts-native/src/project.rs`) measured a 5x repeat for module edges and solved it with
a per-file cache (ts-archunit plan 0076).

Measured on the `recommended` floor gate over 270 files: 0.50–0.86s before this resolver, 0.90–1.07s
after — about 1.5ms per file.

## Root cause

The resolution is correct and the walk is already cached (`core/descendant-cache.ts`); what is not
cached is the **checker answer**. Nothing in `helpers/` may hold that cache: a symbol resolves
against the whole program, so a memo has to respect more than the walk caches do —
`invalidateOnModify`, `registerCacheReset` read as a live binding, forgotten nodes, and **cross-file
edits**, which `packages/ts/src/core/module-edges.ts` line 266 at 8595143 documents as the reason that cache routes through
`resetProjectCache()`.

## Fix

Not decided. A memo in `core/`, keyed by node, invalidated as above, is the shape. The decision is
what it is allowed to key on and when it must be dropped, because a stale symbol is a **wrong
verdict**, not a slow one — the failure mode is worse than the cost it removes, which is why this is
filed rather than added at the end of the PR that created the need.

**[ADR-007](../../../adr/007-isolate-ast-engine-boundary.md) Rule 2 sits beside it.** A per-identifier `getSymbol()` inside an `ExpressionMatcher.matches()`
callback is the chatty per-node pattern that ADR names as one that would not survive an
out-of-process engine; every other checker use in this package is coarse or already batched behind a
per-file cache. That clause's status is `manual`, so the architecture review is its mechanism, and
this record is where the review's finding lives. A memo is what makes the calls batchable later, so
the two horizons take the same fix.

## Related

- [0305](./0305-security-rules-miss-a-global-reached-through-a-local-alias.md) — the fix that
  introduced the resolver, with its own measured cost.
- [0174](../0174-eess-ts-reports-a-clean-gate-with-no-denominator.md) — the other record about a
  gate's honesty rather than its correctness.

## Verification

- [x] measured — the call counts, the distinct-node count, the memo hit rate and the gate timings
      above, all from the architecture review of PR #148.
- [x] dropped-on-purpose — obsolete at the native cutover (see State): the TypeScript this criterion
      is about is gone. _Criterion as written:_ a decision on where the memo lives and what
      invalidates it
- [x] dropped-on-purpose — obsolete at the native cutover (see State): the TypeScript this criterion
      is about is gone. _Criterion as written:_ the fix, with a test that a modified file is not
      answered from a stale symbol
- [x] dropped-on-purpose — obsolete at the native cutover (see State): the TypeScript this criterion
      is about is gone. _Criterion as written:_ a measured before/after on the floor gate
- [x] dropped-on-purpose — obsolete at the native cutover (see State): the TypeScript this criterion
      is about is gone. _Criterion as written:_ `npm run validate` green.

Deferred: none.
