# Bug 1287: a layer or a slice whose glob can match nothing is empty in silence

## Status

- **State:** Draft. Measured on `@nielspeter/eess-ts` 1.4.0 (`@nielspeter/eess` 1.3.0, `eess-binding` 1.5.0, from npm, TypeScript 5.9, Node 24). No red test is written.
- **Severity:** High. **A false green**, in released code: a layered rule passes over an import that it forbids, because one layer is written `'./src/infra/**'`. It is the pass that [bug 1142](./fixed/1142-a-slice-or-layer-whose-glob-misreads-a-folders-name-is-empty-and-says-nothing.md) was graded High for, at the same doors, by a spelling that `include` in a `tsconfig.json` takes. Two things speak for less: `doctor` names the glob, and no rule at hand is known to hold one.
- **Origin:** self-found while [bug 1225](./fixed/1225-a-glob-that-begins-with-a-brace-is-read-as-a-path-from-the-project-whatever-is-in-it.md) was fixed
- **Reported:** 2026-12-31

## Symptom

`src/app/a.ts` imports `src/infra/x.ts`, which imports `src/app/a.ts`. `G` is the glob of one layer beside live ones:

| the rule                                                                                  | `'src/infra/**'` | `'./src/infra/**'`, `'../src/infra/**'`, `'*/infra/**'` |
| ----------------------------------------------------------------------------------------- | ---------------- | ------------------------------------------------------- |
| `slices(p).assignedFrom({ one: G, app: 'src/app/**' }).should().notDependOn('one')`       | found 1          | **green**                                               |
| the same, `.beFreeOfCycles()`                                                             | found 2          | **green**                                               |
| `assignedFrom({ app: 'src/app/**', one: G })`, `.respectLayerOrder('app', 'one')`         | found 1          | **green**                                               |
| `layeredArchitecture(p, { layers: { ui: 'src/ui/**', app: 'src/app/**', infra: G }, … })` | found 3          | **green**                                               |

`diagnose()`, and so `doctor`, names the glob in the slice rules that were asked: "a "./" segment never occurs in an absolute file path". `check` says nothing. Where every slice is empty the rule is red, and `resideInFolder('./src/infra/**')` by itself is a finding.

`'src/nowhere/**'`, a folder that is not there, is green in each too. That is item 2 of [plan 1249](../plans/1249-a-dead-target-is-a-finding.md), which makes an empty layer a finding in a `major`, for a rule may name a layer before its folder is there. A glob that can match nothing in any project is no such rule.

## Root cause

`misread_slices` (`native/crates/eess-ts-native/src/eval_rest.rs`) tells an empty slice among live ones only where its glob misreads the name of a folder that is there. The faults of the glob's own text (`syntactic_fault` in `native/crates/eess-ts-native/src/vacuity.rs`) are asked by `diagnose()`, and by `check` only where every slice is empty.

## Fix

Not decided. The fault of its text told of each slice, as a misread one is, and of a half in its braces (`halves_at_fault`). No right rule can turn red by it, so it needs no `major`. `.expectMissing('one')` over such a glob would stay a finding: nothing can ever come there.

## Verification

- [ ] A red test written first, through `rule.violations()`: each row of the table with each of the three spellings.
- [ ] A layer whose folder is not there is as it was.
- [ ] Every slice empty is told once, and not twice.

Deferred: none
