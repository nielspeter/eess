# Bug 1286: a glob in `or()` that can match nothing is silent beside one that does

## Status

- **State:** Draft. Measured on `@nielspeter/eess-ts` 1.4.0 (`@nielspeter/eess` 1.3.0, `eess-binding` 1.5.0, from npm, TypeScript 5.9, Node 24). No red test is written.
- **Severity:** Medium. **A false green**, in released code, and silent: the folder that the glob names is judged by no rule. `diagnose()` says nothing of it either. No rule at hand is known to hold one. Written alone in the selection the same glob is a finding.
- **Origin:** self-found while [bug 1225](./fixed/1225-a-glob-that-begins-with-a-brace-is-read-as-a-path-from-the-project-whatever-is-in-it.md) was fixed, which tells the same glob in braces
- **Reported:** 2026-12-31

## Symptom

`src/infra/x.ts` imports `src/app/a.ts`, and `src/old/z.ts` is there. `G` is the glob of the first line of the table, and so on:

```ts
modules(p)
  .that()
  .satisfy(or(resideInFolder(G), resideInFolder('src/old/**')))
  .should()
  .notImportFrom('src/app/**')
```

| `G`                 | the answer    | `resideInFolder(G)` alone |
| ------------------- | ------------- | ------------------------- |
| `'src/infra/**'`    | found 1       | found 1                   |
| `'./src/infra/**'`  | **green**     | a finding                 |
| `'../src/infra/**'` | **green**     | a finding                 |
| `'*/infra/**'`      | **green**     | a finding                 |
| `'src/nowhere/**'`  | green, silent | a finding                 |

A detector with two folders is the same: `duplicateBodies(p).inFolder('./src/infra/**').inFolder('src/old/**')` is green over twins that `inFolder('src/infra/**')` finds.

The last line of the table is another question. Such a folder may be there tomorrow, and [plan 1249](../plans/1249-a-dead-target-is-a-finding.md) keeps `or(live, dead)` quiet in a selection. The three above can match nothing in any project.

## Root cause

`dead_selectors` (`native/crates/eess-ts-native/src/vacuity.rs`) asks whether the selection is alive, and one glob that matches keeps an `or()` alive. `misread_beside_a_live_one` asks each glob by itself, but only whether it misreads the name of a folder that is there.

## Fix

Not decided. `halves_at_fault` in the same file asks a glob in braces for the faults of its text, whatever stands beside it. The same question of each positive glob of a selection, and of each `inFolder()`, would tell the three. A right rule cannot turn red by it, for such a glob selects nothing anywhere.

## Verification

- [ ] A red test written first, through `rule.violations()`: the three lines of the table, and the detector with two folders.
- [ ] `or()` with a folder that is not there stays quiet.
- [ ] A glob under `not()`, or behind a `!`, is not told: there it leaves nothing out.

Deferred: none
