# Bug 1270: a chain of layers passes where two of its layers keep no pair

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.4.0 and on the branch of [bug 1262](./fixed/1262-check-passes-a-cross-layer-rule-whose-mapping-pairs-nothing.md). No red test is written.
- **Severity:** Medium. A false green of half a rule, at every door, the command among them; the other half is judged.
- **Origin:** self-found: a row of the table that was made for [bug 1262](./fixed/1262-check-passes-a-cross-layer-rule-whose-mapping-pairs-nothing.md)
- **Reported:** 2026-12-30

## Symptom

`crossLayer()` compares each layer with the next one, so three layers are two comparisons. Here `mapping()` is right for the first and keeps nothing in the second:

```ts
crossLayer(p)
  .layer('routes', 'src/routes/**')
  .layer('schemas', 'src/schemas/**')
  .layer('sdk', 'src/sdk/**')
  .mapping((a, b) => a.getBaseName().replace('-route', '-schema') === b.getBaseName())
  .forEachPair()
  .should(haveConsistentExports(left, right))
  .check() // passes, whatever is in src/sdk
```

It is green at `.check()`, `.warn()`, `.violations()`, `checkAll()` and `eess-ts check`: the receipt has the pairs of the first two layers, so `examined` is not 0. `haveMatchingCounterpart()` is not in it: it finds each file of a left layer that has no pair.

## Root cause

`examined` is one number for all the layers. The finding of [bug 1262](./fixed/1262-check-passes-a-cross-layer-rule-whose-mapping-pairs-nothing.md) is asked only where it is 0 (`judge`, `native/crates/eess-ts-native/src/eval/judge.rs`).

## Fix

Not decided. **The finding of 1262, asked of each two layers by themselves, would cover it**: the same words, with only the two layers that keep nothing in them, and the same ways out. `native/crates/eess-ts-native/src/eval/unpaired.rs` goes over the layers two by two already, and passes over the two that have a declared layer.

**What it would turn red that is right today:** a chain in which two layers hold files that are not meant to pair, and are neighbours only because a chain has an order. `routes`, `schemas`, `sdk`, where the SDK is one file written by hand: the author wanted the first comparison, and the second came with the third layer. The way out there is two rules, or the layer left out; `.expectMissing()` is wrong, for the layer has files. So the `Fix:` needs one more way out, which that of 1262 does not have.

How many such rules there are is not known. Of the repositories at hand none uses `crossLayer()` but this one, whose own rules of that kind are tests. It is red where a rule passed, so it is a `minor` that says so first, as 1262 is.

## Verification

- [ ] Red test written first, through the public door.
