# Bug 1222: a `!` glob beside another in `onlyBeImportedVia()` lets in what it names

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.4.0. No red test is written.
- **Severity:** High. **A false green**, in released code, for a list that reads as a real rule: `onlyBeImportedVia('src/**', '!src/old/**')` reads as "from `src`, but not from `src/old`", and an import by a file of `src/old` passes.
- **Origin:** self-found, building [bug 1260](./fixed/1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md), which is the same defect in `onlyImportFrom()`
- **Reported:** 2026-12-30

## Symptom

`src/infra/db.ts` is imported by `src/app/order.ts` and by `src/old/o.ts`. On eess-ts 1.4.0:

| the rule about `src/infra/db.ts`                   | the answer  |
| -------------------------------------------------- | ----------- |
| `onlyBeImportedVia('!src/old/**')`                 | found 1     |
| `onlyBeImportedVia('src/app/**')`                  | found 1     |
| `onlyBeImportedVia('src/**', '!src/old/**')`       | **found 0** |
| `onlyBeImportedVia('!src/old/**', '!src/gone/**')` | **found 0** |

**What to write today**, two steps, each with one of the globs: `.onlyBeImportedVia('src/**').andShould().onlyBeImportedVia('!src/old/**')`.

## Root cause

A module that imports is allowed where any one of the globs matches its path, and `!src/old/**` matches every path that is not in `src/old`. So a second glob can only allow more (`native/crates/eess-ts-native/src/eval/judge.rs`, `judge_importers`).

## Fix

Not decided. The finding of [bug 1260](./fixed/1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md) says it for `onlyImportFrom()`, where the text of the globs proves that the step can find nothing, and nowhere else. This step has no opposite that forbids, so what is to be written is a second `onlyBeImportedVia()` with the `!` alone.

## Verification

- [ ] Red test written first, through the public door.
