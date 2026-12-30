# Bug 1262: `.check()` passes a `crossLayer()` rule whose mapping pairs nothing

## Status

- **State:** Draft. Reproduced through the public door on `a-missing-target-is-declared`. No red test is written.
- **Severity:** Medium. A false green in a test that calls `.check()`; the command is red over the same rule, and says why.
- **Origin:** self-found while [plan 1248](../plans/1248-expect-missing-names-a-glob-and-a-layer.md) was built: a test of a declared layer expected `.check()` to throw.
- **Reported:** 2026-12-30

## Symptom

Two layers with a file each, and a `mapping()` that is misspelt so that it keeps no pair:

```ts
const pairs = crossLayer(p)
  .layer('app', 'src/app/**')
  .layer('infra', 'src/infra/**')
  .mapping(() => false)
  .forEachPair()
pairs.should(haveConsistentExports(left, right)).check() // passes
pairs.should(satisfyPairCondition('own', judge)).check() // passes
```

The receipt says `examined: 0` and declares nothing. `eess-ts check` over a rule file with the same rule is red with `emitter/pass-without-evidence`. A `modules()` rule that selects nothing throws at `.check()`: "This rule examined 0 subjects".

`haveMatchingCounterpart()` is not in it: it finds each file of the left layer that has no pair.

## Root cause

Not looked for further. A rule over a selection has a finding of its own for a selection of nothing (`nothing_examined` in `native/crates/eess-ts-native/src/eval/judge.rs`), and a rule over pairs has none, so only the gate of the command sees the empty receipt.

## Fix

Not decided. [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) asks evidence of every pass at `.check()`. It turns a green test red, so it is a `minor` that says so. [Plan 1248](../plans/1248-expect-missing-names-a-glob-and-a-layer.md) says already which rule may have no pair: one in which each pair has a layer that is declared missing.

## Verification

- [ ] Red test written first, through the public door.
