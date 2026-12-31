# Bug 1276: a schema condition about fields passes over a selection of types

## Status

- **State:** Draft. Reproduced through the public door. No red test is written.
- **Severity:** Low. **A rule that cannot go red**, and no door says so. None of the repositories at hand has a GraphQL rule.
- **Origin:** self-found, with [bug 1272](./fixed/1272-a-schema-condition-that-names-no-field-can-never-fail.md)
- **Reported:** 2026-12-30

## Symptom

```ts
schemaFromSDL('type Query { a(x: Int): Int } type User { id: ID }')
  .typesNamed('Query')
  .should()
  .acceptArgs('zz')
  .check() // passes, and says that it examined 1
```

The same condition over `.queries()` is red: `Field "Query.a" is missing argument "zz"`. `haveMatchingResolver()` over `typesNamed()` passes in the same way, with no resolver at all.

## Root cause

`acceptArgs()` and `haveMatchingResolver()` ask about a field, and pass over a type (`packages/ts/src/graphql/schema-conditions.ts` says so of the first: "Type-level elements are skipped"). A rule that selects types only has them all passed over, and still counts them as examined, so it is not told that it examined nothing either.

## Fix

Not decided. Over a selection of types alone the condition can never fail, and that is known from the rule as it is written: it could be said in the words of [bug 1272](./fixed/1272-a-schema-condition-that-names-no-field-can-never-fail.md), with `.queries()` or `.mutations()` as the way out. The other reading is that it asks each field of the types that are selected. A rule with no selection has both types and fields, and is judged by its fields; that must stay.

## Verification

- [ ] Red test written first, through the public door: `acceptArgs()` and `haveMatchingResolver()` over `typesNamed()`.
