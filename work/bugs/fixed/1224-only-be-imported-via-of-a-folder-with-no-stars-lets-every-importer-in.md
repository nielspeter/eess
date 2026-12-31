# Bug 1224: `onlyBeImportedVia()` of a `!` folder with no stars lets every importer in

## Status

- **State:** Fixed — 2026-12-30, on `a-star-beside-letters-is-read`: such a rule says that its glob names a folder, and says what to write.
- **Severity:** High. **A false green**, in released code, for a glob that reads as a real rule: `onlyBeImportedVia('!src/old')` reads as "not from `src/old`", and an import by a file of `src/old` passes.
- **Origin:** self-found, building [bug 1222](./1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md)
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

`src/infra/db.ts` is imported by `src/app/order.ts`, `src/old/o.ts` and `src/old/deep/p.ts`. On eess-ts 1.4.0:

| the rule about `src/infra/db.ts`                                            | the answer                 |
| --------------------------------------------------------------------------- | -------------------------- |
| `onlyBeImportedVia('!src/old/**')`                                          | found 2                    |
| `onlyBeImportedVia('!src/old')`, `('!src/old/')`, `('!old')`, `('!**/old')` | **found 0**                |
| `onlyBeImportedVia('src/app/**', '!src/old')`                               | **found 0**                |
| `onlyBeImportedVia('!src/old', '!src/old/**')`                              | **found 0**                |
| `onlyBeImportedVia('src/old')`                                              | found 3: red, the safe way |

**What to write today:** `'!src/old/**'`.

## Root cause

The glob is asked of the path of the file that imports. No file has the path of a folder, so the glob with no `!` matches no file, and the one with it matches every file, whatever stands beside it. It is [bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md) for a glob of who imports, where that bug was about what is imported.

## Fix

The finding of [bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md) says it, and cannot be suppressed: `"!src/old" matches the folder "src/old", which exists, and no file, so it lets every importer in. To name what is in it, write "!src/old/**"`. Where another glob of the step would let the folder in with its stars too, it gives a step to add, as each `!…` of [bug 1222](./1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md) has one of its own.

**It is told where the glob matches no file of the project and does match a folder that is there, and its last name is written in letters.** The first two are the whole of the matter, for a file that imports is asked by its path alone: such a `!…` allows each of them. So more is told than of an import, which has a text too: one name alone, `'!old'`, and one behind stars, `'!**/old'`. The third is for `'!src/*'`, which names the files of a folder that may have none today, and is right.

The glob to write is tried as the rule reads it, before it is given. `'!./src/old/**'` and `'!*/old/**'` match no path of a project, so for `'!./src/old'` and `'!*/old'` the folder's own path is given. The steps of [bug 1222](./1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md)'s finding are tried so too.

The code is `importers()` in `native/crates/eess-ts-native/src/eval/bare_folder.rs`.

**Known limits.**

- `onlyBeImportedVia('!src/old', '!src/app')` is told of both, each with a step to add. With both taken out the step has no glob left, and finds every importer: take that step out too.
- `'!*/old'` of two folders gets no glob to write, for none that begins so matches a path of a project. `'!../old'` is not told.
- `'!./src/old/**'` lets every importer in and says nothing: [bug 1228](../1228-only-be-imported-via-of-a-glob-that-begins-with-a-dot-and-a-slash-lets-every-importer-in.md).

## Verification

- [x] Red first: the answers of eess-ts 1.4.0 above, through its public door.
- [x] Each finding is taken at its word, and finds the importer that had passed: `packages/ts/tests/a-folder-of-who-may-import-is-told.test.ts`, and `native/crates/eess-ts-native/src/eval/bare_folder/tests.rs`.
- [x] **Random lists, judged by eess-ts 1.4.0's own answer**, both over the same files: 2,000 lists of 77 forms, 674 told, and **0 of them finds an importer**. With the glob or the step that it gives, 548 find one. In 12 it finds none: in 10 each file lies under a name that begins with a dot, which no star matches; in one the folder is named `{1..3}`, letter for letter, and 1.4.0 has a finding of its own for that; in one a `?` within braces is asked of a name that begins with a dot, which eess refuses on purpose and picomatch does not. 114 are given no glob: nearly all begin with `*/` or `./` and name more folders than one.
- [x] Each branch that decides, broken by itself: 17 of 17 red.
- [x] No recorded answer changed: none of the recorded rules has the form.

Deferred: none
