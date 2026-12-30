# Bug 1208: a layer's name that is not in the rule's own list is passed over

## Status

- **State:** Draft. Reproduced through the public door on `@nielspeter/eess-ts` 1.3.0 as released (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, TypeScript 5.9, Node 24). No red test is written.
- **Severity:** High. **A false green**, in released code. One letter in a name, or a layer renamed in the list and not in the condition, turns the rule off, and neither `check` nor `doctor` says so.
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30 ([spike 1206](../spikes/1206-a-target-that-names-nothing.md))
- **Reported:** 2026-12-30

## Symptom

`slices(p).assignedFrom({ app: 'src/app/**', infra: 'src/infra/**', legacy: 'src/legacy/**' })`, where `src/legacy` imports `src/app` and `src/app` imports `src/infra`:

| the condition                             | the answer              |
| ----------------------------------------- | ----------------------- |
| `notDependOn('app')`                      | examined 3, found 1     |
| `notDependOn('ap')`, `notDependOn('App')` | **examined 3, found 0** |
| `respectLayerOrder('infra', 'app')`       | examined 3, found 1     |
| `respectLayerOrder('infra', 'ap')`        | **examined 3, found 0** |
| `respectLayerOrder()`, `notDependOn()`    | **examined 3, found 0** |

`eess-ts check` exits 0 on such a rule. `eess-ts doctor` exits 0 too, with "No rules that cannot enforce anything."

## Root cause

The conditions look up each name among the slices and leave out what they do not find. `packages/ts/src/conditions/slice.ts` says so of `respectLayerOrder()`: "A layer not present in the slice set is silently skipped."

It is not the cause of [bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md): no glob and no disk is in it. The rule holds both the list and the name.

## Fix

Not built. Where the slices come from `assignedFrom()`, a name that is not a key of that list is a finding of the rule, with the nearest key first and then all of them. So is a condition that names no layer. An order of one name is not measured here.

**`matching()` is not part of it.** There the names are found on disk, and the documentation's own example is `matching('src/features/*/')` with `notDependOn('legacy', 'deprecated')`: a slice that is not there may be meant. That is the question of [spike 1206](../spikes/1206-a-target-that-names-nothing.md).

**To look at before it is built:** a list of names kept in one place and used by several packages, each with some of the layers. Such an order is meant, and would be red. None is in the rules at hand (one rule with layers, whose three names are its three keys), and the way out is to take the order from the list's own keys. A check that was green can turn red, so the changeset says so.

## Verification

- [ ] Red test written first, through the public door: the table above, with and without `{ ignoreTypeImports: true }`.
- [ ] `layeredArchitecture()` and `strictBoundaries()` answer as before: their names are the list's own keys.
