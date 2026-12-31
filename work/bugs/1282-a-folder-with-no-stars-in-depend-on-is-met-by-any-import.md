# Bug 1282: a `!` before a folder's own path is met by any import in `dependOn()`, and leaves out any module in a selection by `notImportFrom()`

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.4.0. No red test is written.
- **Severity:** High. **A false green**, in released code, for a list that reads as a real rule. No rule at hand has it: `dependOn()` is used once in 372 rule files of 11 projects, a selection by `notImportFrom()` never, and none of their lists of imports has a `!`.
- **Origin:** self-found, building [bug 1223](./fixed/1223-depend-on-and-a-selection-by-not-import-from-read-a-negated-glob-beside-another-as-everything-else.md)
- **Reported:** 2026-12-31

## Symptom

On eess-ts 1.4.0. `src/app/a.ts` imports `src/log/log.ts` alone, and has no default export:

| the rule about `src/app/a.ts`                                       | the answer                              |
| ------------------------------------------------------------------- | --------------------------------------- |
| `.satisfy(dependOn('!src/log/**'))`                                 | found 1                                 |
| `.satisfy(dependOn('!src/log'))`                                    | **found 0**                             |
| `.that().notImportFrom('!src/log/**').should().haveDefaultExport()` | found 1                                 |
| `.that().notImportFrom('!src/log').should().haveDefaultExport()`    | **passed over**, `a.ts` is not selected |

Where nothing else is selected the last one says that it examined none. A module that imports nothing is selected, and most projects have one, so in those nothing is said.

**What to write today:** `'!src/log/**'`.

## Root cause

That of [bug 1224](./fixed/1224-only-be-imported-via-of-a-folder-with-no-stars-lets-every-importer-in.md), in two more words: an import leads to a file, and no file has the path of a folder, so the `!` holds for every import. The finding of [bug 1207](./fixed/1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md) asks the condition `notImportFrom()`, `onlyImportFrom()` and `onlyBeImportedVia()`, and a selection by `importFrom()`, and not these two (`silent()` and `selecting()` in `native/crates/eess-ts-native/src/eval/bare_folder.rs`).

Without a `!` neither is silent: `dependOn('src/log')` finds each module, and `notImportFrom('src/log')` selects more than is meant.

## Fix

Not decided. The finding of [bug 1224](./fixed/1224-only-be-imported-via-of-a-folder-with-no-stars-lets-every-importer-in.md) can say it: the glob to write is the folder's with `/**`, tried as the rule reads it before it is given.

## Verification

- [ ] Red test written first, through the public door, for the condition and for the selection.
