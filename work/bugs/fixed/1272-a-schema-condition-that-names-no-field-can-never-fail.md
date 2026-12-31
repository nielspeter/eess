# Bug 1272: a schema condition that names no field or argument can never fail

## Status

- **State:** Fixed.
- **Severity:** Low. **A rule that cannot go red**, and no door says so. It takes a list that is spread into the call and is empty, and none of the repositories at hand has a GraphQL rule.
- **Origin:** self-found, with [bug 1271](./1271-a-condition-with-an-empty-list-can-never-fail.md), which is the same slip in the conditions of `modules()` and `slices()`
- **Reported:** 2026-12-30

## Symptom

```ts
const required: string[] = [] // read from somewhere, and empty since
schemaFromSDL('type Query { a: Int }')
  .queries()
  .should()
  .acceptArgs(...required)
  .check() // passes, whatever arguments the queries take
```

`haveFields()` with no names passes in the same way. Each is red with a name that is not there: `Field "Query.a" is missing argument "zz"`.

## Root cause

Each name that is missing is a finding (`native/crates/eess-ts-native/src/graphql/mod.rs`), and of no names none is. A schema rule reads no project and is judged before the rules over modules are, so the finding of [bug 1271](./1271-a-condition-with-an-empty-list-can-never-fail.md) does not reach it.

## Fix

The words of [bug 1271](./1271-a-condition-with-an-empty-list-can-never-fail.md), from the same function, said by the schema rule itself:

```
acceptArgs() names no argument, so it asks nothing and can never fail. Name the arguments that it is about.
Where the list is rightly empty, leave this condition out while it is, and the whole rule if it has no other.
```

- It is said of the condition, also where the rule has others, beside what those find.
- Nothing is said of a rule with `.expectEmpty()`, as in [bug 1271](./1271-a-condition-with-an-empty-list-can-never-fail.md), nor of one that selects nothing, which is red already.
- `diagnose()` and `doctor` tell it where the rule has no other condition.
- No comment, no `.excluding()` and no baseline takes it away ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md)).

A rule that was green can turn red, so it is a `minor` that says so first. Of every other condition of eess-ts that takes a list: `havePropertyNamed()`, `notHavePropertyNamed()`, `haveArgumentWithProperty()` and `notHaveArgumentWithProperty()` refuse an empty one when they are written.

**Left as it is:** `acceptArgs()` with names, over a selection of types, passes too, for another reason: [bug 1276](../1276-a-schema-condition-about-fields-passes-over-a-selection-of-types.md).

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-condition-given-an-empty-list-is-told.test.ts`, which holds the two beside the four of [bug 1271](./1271-a-condition-with-an-empty-list-can-never-fail.md). Its three new cases were red before the fix.
- [x] The engine's own test holds the same words, alone, beside another condition and with `.expectEmpty()`.
