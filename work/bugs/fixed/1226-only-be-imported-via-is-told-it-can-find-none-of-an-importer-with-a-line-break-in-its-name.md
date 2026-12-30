# Bug 1226: `onlyBeImportedVia()` is told that it can find none, over an importer with a line break in its name

## Status

- **State:** Fixed — 2026-12-30, on `a-star-beside-letters-is-read`: a step that finds a file that imports is not told that it can find none.
- **Severity:** Low. A finding that nothing lowers, and wrong: it stands in the place of the one that the rule has. It asks for a file whose name holds a line break. It was never in a version without [bug 1222](./1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md)'s fix.
- **Origin:** the review of [bug 1222](./1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md), which left out for importers what [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md) asks for imports
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

`src/infra/db.ts` is imported by `src/old/a\nb.ts`, whose name holds a line break:

| the rule about `src/infra/db.ts`             | eess-ts 1.4.0 | before this fix                |
| -------------------------------------------- | ------------- | ------------------------------ |
| `onlyBeImportedVia('src/**', '!src/old/*')`  | found 1       | **told that it can find none** |
| `onlyBeImportedVia('src/**', '!src/old/**')` | found 0       | told, rightly                  |

## Root cause

No `**` holds a line break, and `*` does. So `src/**` does not allow all that `src/old/*` names, though the text reads so. For `onlyImportFrom()` a step that finds an import of the project is not told, whatever its text says. For `onlyBeImportedVia()` nothing asked.

## Fix

The same is asked of the files of the project that import another: `finds_an_importer()` in `native/crates/eess-ts-native/src/eval/allows_all.rs`. Such a rule has the finding that it had.

In a project that has no such file, `'src/**', '!src/old/*'` is still told, though one could be made. That is as for `onlyImportFrom()`, and is left so.

## Verification

- [x] Red first: the answers of eess-ts 1.4.0 above, through its public door, and the test without the fix.
- [x] `native/crates/eess-ts-native/src/eval/allows_all/tests.rs`, `a_rule_that_finds_an_importer_is_not_told_that_it_can_find_none`: with the line break it is found, and without it the rule is told. It is a Rust test, for a file of that name cannot be written on every system.

Deferred: none
