# Bug 1271: a condition that is given an empty list of names or globs can never fail

## Status

- **State:** Fixed. Reproduced through the public door on eess-ts 1.4.0 and on the branch of [bug 1262](./1262-check-passes-a-cross-layer-rule-whose-mapping-pairs-nothing.md).
- **Severity:** Medium. **A rule that cannot go red**, and no door says so. Nobody writes `notDependOn()` with no names by hand; a list that is spread into the call, and has become empty, writes it for them.
- **Origin:** self-found: a row of the table that was made for [bug 1262](./1262-check-passes-a-cross-layer-rule-whose-mapping-pairs-nothing.md)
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

Over a project with imports, each condition given an empty list, before the fix:

| the rule                                                                                                       | the answer                  |
| -------------------------------------------------------------------------------------------------------------- | --------------------------- |
| `slices(p).matching(…)`: `notDependOn()`, `notDependOn([], options)`, `respectLayerOrder()`                    | **green**                   |
| `modules(p)`: `notImportFrom()`, `notImportFromWithOptions([], options)`, `onlyHaveTypeImportsFrom()`          | **green**                   |
| `slices(p).assignedFrom(…)`: `notDependOn()`, `respectLayerOrder()`                                            | red, a finding of the rule  |
| `modules(p)`: `onlyImportFrom()`, `onlyBeImportedVia()`, `dependOn()`                                          | red, for nothing is allowed |
| `havePropertyNamed()`, `notHavePropertyNamed()`, `haveArgumentWithProperty()`, `notHaveArgumentWithProperty()` | refused when it is written  |

## Root cause

A ban on a list holds where the list is empty. The property conditions refuse it by name, "notHavePropertyNamed() requires at least one property name". For the slices of `assignedFrom()` it is a finding since [bug 1208](./1208-a-layer-name-that-is-not-in-the-rules-own-list-is-passed-over.md) (`names_no_slice`, `native/crates/eess-ts-native/src/eval_rest.rs`), which left the names after `matching()` alone, for a folder that is not there may be meant. An empty list names no folder, so that reason does not hold for it.

## Fix

A finding of the rule, as `tsconfig(p).requires({})` has always been one, for **each condition of which it is certain that it finds nothing in any project**:

| the condition                                                                                         | with an empty list               | said    |
| ----------------------------------------------------------------------------------------------------- | -------------------------------- | ------- |
| `notImportFrom()`, `notImportFromWithOptions([], …)`, `mustNotDependOn()`                             | forbids no import                | yes     |
| `onlyHaveTypeImportsFrom()`, `typeOnlyFrom()`                                                         | asks it of no import             | yes     |
| `notDependOn()`, `notDependOn([], …)`, `respectLayerOrder()`, after `matching()` and `assignedFrom()` | forbids no slice, orders none    | yes     |
| `onlyImportFrom()`, `onlyBeImportedVia()`                                                             | allows nothing: finds every one  | nothing |
| `dependOn()`                                                                                          | asks for one that nothing can be | nothing |

```
notDependOn() names no slice, so it asks nothing and can never fail. Name the slices that it is about. Where the list is rightly empty, leave this condition out while it is, and the whole rule if it has no other.
```

**Who writes an empty list and is right?** One rule written for each package or folder from a map, of which one forbids nothing: `{ app: ['**/infra/**'], infra: [] }`; and a list of what is to go, once it has gone. The code is right, and the rule for it checks nothing, so it says so, with what to write. The presets leave the rule out already: `layeredArchitecture()` with one layer has none for type imports. In the repositories at hand nobody is met by it: of 218 such calls (many of them copies of one another) none has an empty list, and the two that spread one spread a constant.

- It is said of the condition, also where the rule has others, beside what those find. [Bug 1208](./1208-a-layer-name-that-is-not-in-the-rules-own-list-is-passed-over.md) had it so for `assignedFrom()`, and `matching()` has the same words now. Its way out was "remove the condition", which leaves a rule with none, and that is red too: it says to leave the whole rule out.
- Nothing is said of a rule with `.expectEmpty()` that selects no module: the first that comes turns it red, and once the declaration is gone the list is told of.
- `diagnose()` and `doctor` tell it as they tell every rule that asserts nothing, where the rule has no other condition.
- No comment, no `.excluding()` and no baseline takes it away ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md)).

The code is `native/crates/eess-ts-native/src/eval/asks_nothing.rs`.

**Left as it is:** `haveFields()` and `acceptArgs()` of a GraphQL schema with no names, [bug 1272](../1272-a-schema-condition-that-names-no-field-can-never-fail.md). [Bug 0938](../0938-a-list-of-columns-that-came-out-empty-asks-for-any-table.md) is the same slip in eess-md, and [bug 0867](../0867-a-kind-filter-with-no-kind-selects-nothing-and-passes.md) that of a filter.

## Verification

- [x] Red test written first, through the public doors: `packages/ts/tests/a-condition-given-an-empty-list-is-told.test.ts`. 13 of its 20 cases were red; the 7 that hold what stays were green.
- [x] What the finding says to do is tried as it is written: the condition named, and the rule left out while its list is empty.
- [x] The crate's own test beside it, over a project in memory, and each branch that decides broken by itself: 11, each red.
