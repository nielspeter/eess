# Bug 1227: a `!` glob with a star beside letters is not told of under another glob

## Status

- **State:** Fixed — 2026-12-30, on `a-star-beside-letters-is-read`: `'**', '!**/*.test.ts'` is told as `'**', '!src/infra/**'` is.
- **Severity:** High. **A false green**, in released code, for a list that reads as a real rule: `onlyImportFrom('**', '!**/*.test.ts')` reads as "anything but a test", and an import of a test passes.
- **Origin:** a known limit of bugs [1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md) and [1222](./1222-a-negated-glob-beside-another-in-only-be-imported-via-lets-in-what-it-names.md), whose finding reads only the globs that it knows
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

`src/app/a.ts` imports `./x.test.js`, and `tools/run.ts` imports `src/infra/db.ts`:

| the rule                                                    | eess-ts 1.4.0 | before this fix |
| ----------------------------------------------------------- | ------------- | --------------- |
| `onlyImportFrom('!**/*.test.ts')` of `src/app/a.ts`         | found 1       | found 1         |
| `onlyImportFrom('**', '!**/*.test.ts')` of `src/app/a.ts`   | **found 0**   | **found 0**     |
| `onlyBeImportedVia('**', '!**/*n.ts')` of `src/infra/db.ts` | **found 0**   | **found 0**     |

**What to write today:** `.notImportFrom('**/*.test.ts')`, or `.onlyBeImportedVia('!**/*n.ts')` as a step of its own.

## Root cause

That of [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md): an import is allowed where any one of the globs allows it. Its finding reads a glob only where each name in it is letters, `*` or `**`, and `*.test.ts` is none of these.

## Fix

**In a `!…` a star may be beside letters**, `*.test.ts`, `d*`, `i*a`, `node:*`. Such a star crosses no slash, and takes no dot at the beginning of a name, so what it matches is one name that a `**` matches too. The glob that is to allow it all is read as before: what stands before its `/**` is to be the same text in both, and has no such star.

Nothing else is let in. A name that begins with a dot and has a star is not read, for `.*` may be `..`, which no `**` matches. Nor are two stars beside letters, or a star beside a brace, `'!**/*.{test,spec}.ts'`: that one finds nothing and is as silent as before.

The code is `starred()` in `native/crates/eess-ts-native/src/eval/allows_all.rs`.

## Verification

- [x] Red first: the answers of eess-ts 1.4.0 above, through its public door.
- [x] Each finding is taken at its word, over an import or an importer that had passed: `packages/ts/tests/a-negated-glob-beside-another-is-told.test.ts`, `packages/ts/tests/a-negated-glob-of-who-may-import-is-told.test.ts`, and `native/crates/eess-ts-native/src/eval/allows_all/tests.rs`.
- [x] **The run of random globs of [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md), judged by eess-ts 1.4.0's own answer.** Eleven forms with a star beside something were added to its 66, right and wrong ones (`.*n`, `*..`, `*{a,b}`), and drawn as often as a plain name. 5,000 lists for each condition. `onlyImportFrom()`: 881 told, 697 of them with a star beside letters in a `!…`, asked over 5,801 names: **0 finds one**, and in 842 a `!…` names one by itself. `onlyBeImportedVia()`: 854 told, 686 with such a star, over 2,055 names: **0 finds one**, and in 291 a `!…` names one by itself.
- [x] Each branch that decides, broken by itself: 7 of 7 red.
- [x] No recorded answer changed: none of the recorded rules has the form.

Deferred: none
