# Bug 1190: a slice, a layer and `beImported()` see no import of a file that has no `import` and no `export`

## Status

- **State:** Fixed — 2026-12-29, on `an-import-of-a-script-is-a-dependency`: the rules that go from file to file take the file an import leads to, whether or not TypeScript calls it a module.
- **Severity:** Medium. **A false green, in released code**, in every version, and a false red. One import in 105,437 at hand is of such a file.
- **Origin:** self-found · the fix of [bug 1189](./1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`src/db/setup.ts` holds `globalThis.x = 1` and nothing else. `src/ui/u.ts` holds `import '../db/setup.js'`, for what the file does.

| asked                                                                                                                | answer, before                        | with `export {}` in `setup.ts` |
| -------------------------------------------------------------------------------------------------------------------- | ------------------------------------- | ------------------------------ |
| `slices(p)….should().respectLayerOrder('db', 'ui')`                                                                  | **nothing**                           | ui imports the higher layer db |
| `slices(p)….should().notDependOn('db')`                                                                              | **nothing**                           | ui imports the slice db        |
| `onlyBeImportedVia('**/db/**')` of `setup.ts`                                                                        | **nothing**                           | reported                       |
| `beImported()` of `setup.ts`                                                                                         | "is not imported by any other module" | nothing                        |
| `notImportFrom('**/setup.ts')`, since [bug 1189](./1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md) | finds it                              | finds it                       |

## Root cause

By reading: TypeScript calls such a file "not a module" and gives its import no symbol, so the engine takes the file away again (`unresolve_scripts`, `native/crates/eess-ts-native/src/project.rs`), as 0.16.0 found none. The rules in the table read the file alone (`resolved_path`).

## Fix

Since [bug 1189](./1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md) such an import keeps where it leads. The graph of slices (`native/crates/eess-ts-native/src/eval_rest.rs`) and the importers of a file (`native/crates/eess-ts-native/src/eval/judge.rs`) read that, so they answer as they do with an `export {}` in the file. An import that leads to no file of the project still adds nothing to them. The preset `layeredArchitecture()` is made of these rules and has it too.

Over 871 projects at hand, `beImported()`, `onlyBeImportedVia()` with a glob that nothing matches, and `beFreeOfCycles()` over `src/*/` give 87,541 findings before and 87,544 after: four importers that were not seen, and one "is not imported by any other module" of a file that is. Nothing else changed.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/an-import-of-a-script-is-a-dependency.test.ts`. Each of six rules answers as it does with an `export {}` in the file, on disk and held in memory; all 14 tests were red before.

Deferred: none
