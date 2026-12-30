# Bug 1272: a schema condition that names no field or argument can never fail

## Status

- **State:** Draft. Reproduced through the public door on the branch of [bug 1271](./fixed/1271-a-condition-with-an-empty-list-can-never-fail.md). No red test is written.
- **Severity:** Low. **A rule that cannot go red**, and no door says so. It takes a list that is spread into the call and is empty, and none of the repositories at hand has a GraphQL rule.
- **Origin:** self-found, with [bug 1271](./fixed/1271-a-condition-with-an-empty-list-can-never-fail.md), which is the same slip in the conditions of `modules()` and `slices()`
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

Each name that is missing is a finding (`native/crates/eess-ts-native/src/graphql/mod.rs`), and of no names none is. A schema rule reads no project and is judged before the rules over modules are, so the finding of [bug 1271](./fixed/1271-a-condition-with-an-empty-list-can-never-fail.md) does not reach it.

## Fix

Not decided. The words of [bug 1271](./fixed/1271-a-condition-with-an-empty-list-can-never-fail.md) fit: "haveFields() names no field, so it asks nothing and can never fail." A schema rule needs a place of its own to say them. It turns a green rule red, so it is a `minor` that says so first.

Of every other condition of eess-ts that takes a list: `havePropertyNamed()`, `notHavePropertyNamed()`, `haveArgumentWithProperty()` and `notHaveArgumentWithProperty()` refuse an empty one when they are written.

## Verification

- [ ] Red test written first, through the public door: `haveFields()` and `acceptArgs()` with an empty list.
