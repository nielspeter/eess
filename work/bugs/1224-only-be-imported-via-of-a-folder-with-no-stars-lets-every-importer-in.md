# Bug 1224: `onlyBeImportedVia()` of a `!` folder with no stars lets every importer in

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.4.0. No red test is written.
- **Severity:** High. **A false green**, in released code, for a glob that reads as a real rule: `onlyBeImportedVia('!src/old')` reads as "not from `src/old`", and an import by a file of `src/old` passes.
- **Origin:** self-found, building [bug 1222](./fixed/1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md)
- **Reported:** 2026-12-30

## Symptom

`src/infra/db.ts` is imported by `src/app/order.ts` and by `src/old/o.ts`. On eess-ts 1.4.0:

| the rule about `src/infra/db.ts`     | the answer  |
| ------------------------------------ | ----------- |
| `onlyBeImportedVia('!src/old/**')`   | found 1     |
| `onlyBeImportedVia('!src/old')`      | **found 0** |
| `onlyBeImportedVia('!./src/old/**')` | **found 0** |

**What to write today:** `'!src/old/**'`.

## Root cause

The glob is asked of the path of the file that imports. No file has the path of a folder, and none has a path that starts with `./`, so the glob with no `!` matches no file and the one with it matches every file. With no `!` the same globs are red: they allow nobody.

It is [bug 1207](./fixed/1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md) for a glob of who imports, where that bug was about what is imported.

## Fix

Not decided. The finding of [bug 1207](./fixed/1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md) can say it. `with_stars()` in `native/crates/eess-ts-native/src/eval/allows_all.rs` has the glob to write already, for the steps that [bug 1222](./fixed/1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md) tells to write.

## Verification

- [ ] Red test written first, through the public door.
