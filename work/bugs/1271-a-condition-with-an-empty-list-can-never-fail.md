# Bug 1271: a condition that is given an empty list of names or globs can never fail

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.4.0 and on the branch of [bug 1262](./fixed/1262-check-passes-a-cross-layer-rule-whose-mapping-pairs-nothing.md). No red test is written.
- **Severity:** Medium. **A rule that cannot go red**, and no door says so. Nobody writes `notDependOn()` with no names by hand; a list that is spread into the call, and has become empty, writes it for them.
- **Origin:** self-found: a row of the table that was made for [bug 1262](./fixed/1262-check-passes-a-cross-layer-rule-whose-mapping-pairs-nothing.md)
- **Reported:** 2026-12-30

## Symptom

```ts
const legacy = readdirSync('src/features').filter((name) => name.startsWith('old-')) // [] since the last was renamed
slices(p)
  .matching('src/features/*')
  .should()
  .notDependOn(...legacy)
  .check() // passes, whatever imports what
```

Over a project with imports, each condition given an empty list:

| the rule                                                                                                       | the answer                  |
| -------------------------------------------------------------------------------------------------------------- | --------------------------- |
| `slices(p).matching(…)`: `notDependOn()`, `notDependOn([], options)`, `respectLayerOrder()`                    | **green**                   |
| `modules(p)`: `notImportFrom()`, `notImportFromWithOptions([], options)`, `onlyHaveTypeImportsFrom()`          | **green**                   |
| `slices(p).assignedFrom(…)`: `notDependOn()`, `respectLayerOrder()`                                            | red, a finding of the rule  |
| `modules(p)`: `onlyImportFrom()`, `onlyBeImportedVia()`, `dependOn()`                                          | red, for nothing is allowed |
| `havePropertyNamed()`, `notHavePropertyNamed()`, `haveArgumentWithProperty()`, `notHaveArgumentWithProperty()` | refused when it is written  |

## Root cause

A ban on a list holds where the list is empty. The property conditions refuse it by name, "notHavePropertyNamed() requires at least one property name". For the slices of `assignedFrom()` it is a finding since [bug 1208](./fixed/1208-a-layer-name-that-is-not-in-the-rules-own-list-is-passed-over.md) (`names_no_slice`, `native/crates/eess-ts-native/src/eval_rest.rs`), which left the names after `matching()` alone, for a folder that is not there may be meant. An empty list names no folder, so that reason does not hold for it.

## Fix

Not decided. The words that `assignedFrom()` has are right for `matching()` as they are: "notDependOn() names no slice, so it asks nothing and can never fail. Name the slices that it is about, or remove the condition." The conditions of `modules()` need the same of globs. The author with a list that is rightly empty for now leaves the condition out while it is, `if (legacy.length > 0)`.

It turns a green rule red, so it is a `minor` that says so first.

[Bug 0938](./0938-a-list-of-columns-that-came-out-empty-asks-for-any-table.md) is the same slip in eess-md, and [bug 0867](./0867-a-kind-filter-with-no-kind-selects-nothing-and-passes.md) that of a filter.

## Verification

- [ ] Red test written first, through the public door: each green row above.
