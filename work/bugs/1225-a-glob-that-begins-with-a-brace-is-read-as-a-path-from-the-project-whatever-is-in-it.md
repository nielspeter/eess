# Bug 1225: a glob that begins with a brace is read as a path from the project's folder, whatever is in the braces

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.4.0. No red test is written.
- **Severity:** High. **A false green**, in released code, for a glob that reads as a real rule: `notImportFrom('{/work/p/src/infra/**,/work/p/src/old/**}')` finds no import, and each of the two globs by itself finds its own.
- **Origin:** self-found, building [bug 1260](./fixed/1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md)
- **Reported:** 2026-12-30

## Symptom

`src/app/a.ts` imports `../infra/x.js` and `../old/x.js`. `R` is the absolute path of the folder of the `tsconfig.json`, `app` in its repository. On eess-ts 1.4.0:

| the glob of `notImportFrom()`          | the answer                        |
| -------------------------------------- | --------------------------------- |
| `R/src/infra/**`                       | found 1                           |
| `{R/src/infra/**,R/src/old/**}`        | **found 0**                       |
| `R/src/{infra,old}/**`                 | found 2                           |
| `**/app/src/old/**`                    | found 1                           |
| `{app/src/infra/**,**/app/src/old/**}` | **found 0**                       |
| `../infra/**`                          | a finding that says what to write |
| `{../infra/**,../old/**}`              | **found 0**                       |

`{src/infra/**,src/old/**}` is right, and so is `{**/infra/**,**/old/**}` for a file under the folder of the `tsconfig.json`.

In a selection it is loud: `.that().resideInFolder('{R/src/infra/**,R/src/old/**}')` selects nothing, and the rule says that it examined nothing.

**What to write today:** what the globs share before the braces, `R/src/{infra,old}/**`.

## Root cause

By which names a path is asked is read from the first characters of the glob as it is written: `/` for the absolute path, `**/` for the path from the repository too (`PathGlob::file` in `native/crates/eess-kernel-native/src/path_universe.rs`). A `{` is neither, so the glob is asked of the path from the project's folder alone. The text of the glob is read before its braces are, and so is `../` for the finding of [bug 1181](./fixed/1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md).

## Fix

Not decided. Either each glob that the braces make is read by its own beginning, which changes what a green rule finds, or a glob whose braces hold two kinds of beginning, or another than its own, is a finding that says what to write.

## Verification

- [ ] Red test written first, through the public door, for each beginning.
