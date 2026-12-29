# Bug 1190: a slice, a layer and `beImported()` see no import of a file that has no `import` and no `export`

## Status

- **State:** Draft. Reproduced through the public door on this tree and on 0.16.0, which do the same. No red test is written.
- **Severity:** Medium. **A false green, in released code**, in every version, and a false red. One import in 105,437 at hand is of such a file.
- **Origin:** self-found · the fix of [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

`src/db/setup.ts` holds `globalThis.x = 1` and nothing else. `src/ui/u.ts` holds `import '../db/setup.js'`, for what the file does.

| asked                                                                                                                      | answer                                | with `export {}` in `setup.ts` |
| -------------------------------------------------------------------------------------------------------------------------- | ------------------------------------- | ------------------------------ |
| `slices(p)….should().respectLayerOrder('db', 'ui')`                                                                        | **nothing**                           | ui imports the higher layer db |
| `slices(p)….should().notDependOn('db')`                                                                                    | **nothing**                           | ui imports the slice db        |
| `onlyBeImportedVia('**/db/**')` of `setup.ts`                                                                              | **nothing**                           | reported                       |
| `beImported()` of `setup.ts`                                                                                               | "is not imported by any other module" | nothing                        |
| `notImportFrom('**/setup.ts')`, since [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md) | finds it                              | finds it                       |

## Root cause

By reading: TypeScript calls such a file "not a module" and gives its import no symbol, so the engine takes the file away again (`unresolve_scripts`, `native/crates/eess-ts-native/src/project.rs`), as 0.16.0 found none. The rules in the table read the file alone (`resolved_path`).

## Fix

Not built. To weigh: since [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md) such an import keeps where it leads (`leads_to`). Where that is a file of the project, these rules can take it for the dependency it is.

## Verification

- [ ] Red test written first, through the public door: the table above.

Deferred: none
