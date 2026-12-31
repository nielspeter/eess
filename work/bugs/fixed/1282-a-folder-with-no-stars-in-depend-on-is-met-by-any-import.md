# Bug 1282: a `!` before a folder's own path is met by any import in `dependOn()`, and leaves out any module in a selection by `notImportFrom()`

## Status

- **State:** Fixed — 2026-12-31, on `a-negated-glob-in-depend-on-is-told`: both are told, by the finding of [bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md).
- **Severity:** High. **A false green**, in released code, for a list that reads as a real rule. No rule at hand has it: `dependOn()` is used once in 372 rule files of 11 projects, a selection by `notImportFrom()` never, and none of their lists of imports has a `!`.
- **Origin:** self-found, building [bug 1223](./1223-depend-on-and-a-selection-by-not-import-from-read-a-negated-glob-beside-another-as-everything-else.md)
- **Reported:** 2026-12-31 · **Fixed:** 2026-12-31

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

That of [bug 1224](./1224-only-be-imported-via-of-a-folder-with-no-stars-lets-every-importer-in.md), in two more words: an import leads to a file, and no file has the path of a folder, so the `!` holds for every import. The finding of [bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md) asked the condition `notImportFrom()`, `onlyImportFrom()` and `onlyBeImportedVia()`, and a selection by `importFrom()`, and not these two (`silent()` and `selecting()` in `native/crates/eess-ts-native/src/eval/bare_folder.rs`).

Without a `!` neither is silent: `dependOn('src/log')` finds each module, and `notImportFrom('src/log')` selects more than is meant.

## Fix

**The finding of [bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md) is asked of both words**, where the glob has a `!`, and nothing waives it. It says what comes of it, "any import meets it", "any import leaves its module out", and the glob to write, tried as the rule reads it. A scope alone, `'!@acme'`, is told in the same way. Nothing is told where 1207 tells nothing: an import may be written as the glob is, or one name alone is a package's.

Where another glob of the list matches what is in the folder, `'!src/log/**'` would take nothing out either. Mostly [bug 1223](./1223-depend-on-and-a-selection-by-not-import-from-read-a-negated-glob-beside-another-as-everything-else.md) tells that first. Where its proof does not hold, this finding says to write what that one does.

The code is in `native/crates/eess-ts-native/src/eval/bare_folder.rs`.

## Verification

- [x] Red first, through the public door: 11 of the 12 tests of it in `packages/ts/tests/a-negated-glob-in-depend-on-is-told.test.ts`, on the engine with the one above mended. The twelfth holds what is told nothing.
- [x] Over 1,400 random lists with such a glob, 656 are told in each word, by the engine as built. By eess-ts 1.4.0 any import passes each glob that is told, and what is said to write finds one in all 1,312: the glob in 1,082, the other steps in 230.
- [x] Each branch that decides, broken by itself: 10 of 10 red, and 13 of the bugs before in the functions that changed.
- [x] No recorded answer changed: eess-ts's crate with its recorded cases, 30 targets.

Deferred: none
