# Bug 1208: a layer's name that is not in the rule's own list is passed over

## Status

- **State:** Fixed — 2026-12-30, on `a-ban-that-cannot-bite`: a condition that names no slice of its own rule is a finding of the rule.
- **Severity:** High. **A false green**, in released code. One letter in a name, or a layer renamed in the list and not in the condition, turns the rule off, and neither `check` nor `doctor` says so.
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30 ([spike 1206](../../spikes/1206-a-target-that-names-nothing.md))
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

As it was in 1.3.0. `slices(p).assignedFrom({ app: 'src/app/**', infra: 'src/infra/**', legacy: 'src/legacy/**' })`, where `src/legacy` imports `src/app` and `src/app` imports `src/infra`:

| the condition                             | the answer              |
| ----------------------------------------- | ----------------------- |
| `notDependOn('app')`                      | examined 3, found 1     |
| `notDependOn('ap')`, `notDependOn('App')` | **examined 3, found 0** |
| `respectLayerOrder('infra', 'app')`       | examined 3, found 1     |
| `respectLayerOrder('infra', 'ap')`        | **examined 3, found 0** |
| `respectLayerOrder()`, `notDependOn()`    | **examined 3, found 0** |

`eess-ts check` exits 0 on such a rule. `eess-ts doctor` exits 0 too, with "No rules that cannot enforce anything."

## Root cause

The conditions look up each name among the slices and leave out what they do not find. `packages/ts/src/conditions/slice.ts` said so of `respectLayerOrder()`: "A layer not present in the slice set is silently skipped."

It is not the cause of [bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md): no glob and no disk is in it. The rule holds both the list and the name.

## Fix

**Where the slices come from `assignedFrom()`, a condition that asks nothing for want of a slice is a finding of the rule:**

- a name in `notDependOn()` that is no key of the map. The finding names each such name and every key there is, in the map's order; a list of layers is short, so no guess is made at which was meant;
- an order in `respectLayerOrder()` with such a name, where **fewer than two of its names are keys, and the map has a key that it does not name**: nothing is compared then;
- a condition that names no slice at all.

No comment, no `.excluding()` and no baseline takes the finding away ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md)). The rule holds both the list and the name, so no disk is asked and no declaration is needed. It is one finding for each condition, and what the names that are right find in the code is reported beside it.

**As it was:**

- **an order with two or more layers that are keys, and one that is not.** `respectLayerOrder()` says of itself "A layer not present in the slice set is silently skipped", in the types that 1.3.0 ships, and one order kept for several packages rests on that. A package with a single layer has the same right to it: `respectLayerOrder(...order)` over `{ domain }`, whose every key the order names. So such a run is rightly green, and a 1.x may not turn it red. **A misspelt layer among two or more is still passed over in silence**: `respectLayerOrder('ui', 'ap', 'infra')`. That is for a 2.0;
- **a key whose slice holds no file.** The name is right and the glob is what is dead: item g of [spike 1206](../../spikes/1206-a-target-that-names-nothing.md);
- **every name after `matching()`.** Its names are the folders there are, and the documentation's own example is `matching('src/features/*/')` with `notDependOn('legacy', 'deprecated')`: a slice that is not there may be meant. That is the same spike's question;
- **an order of one name**, `respectLayerOrder('app')`: examined 3, found 0. It can never fail either, but its name is right, and an order made from a list has one name while there is one layer.

**Where else a rule names a layer:** `crossLayer()` gives its layers names, and no condition of it takes one back. `layeredArchitecture()` makes the order from the keys of its own `layers`; its `typeImportsAllowed` holds globs, and a layer's name there (`'services'`) is a selector that matches nothing, which was red already.

The code is `names_no_slice` in `native/crates/eess-ts-native/src/eval_rest.rs`.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/core/a-slice-name-that-the-rule-does-not-define.test.ts`: the table above, with and without `{ ignoreTypeImports: true }`, `check()` and `eess-ts check`; 11 of its 14 cases were red on 1.3.0's engine.
- [x] **Narrowed after a review**: the first version told every undefined name in an order, against what the method's own documentation promises. An order kept for several packages is a test now, and so is one over a package with a single layer, which the second told.
- [x] `layeredArchitecture()` answers as before: its names are the list's own keys. `strictBoundaries()` has no slice condition with a name.
- [x] The crate's own test beside it, and each branch that decides broken by itself: 8, each red.
- [x] One of eess's own tests held the fault: "passes notDependOn when no forbidden dependencies exist" (`packages/ts/tests/builders/slice-rule-builder.test.ts`) forbade `controllers` over a map without it. It defines the slice now. Its recorded case, and the same case as a rule file, are pinned as decided.
- [x] The rules of three real projects and of this repository, put to the released engine and to this one ([bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md) has the count): two of them hold such a condition, and neither names a layer that is not in its list.

Deferred: none
