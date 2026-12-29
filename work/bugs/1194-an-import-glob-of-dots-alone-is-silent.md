# Bug 1194: `notImportFrom('.')` and `'..'` find no import, and nothing says so

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0, 0.16.0 and after the fix of
  [bug 1181](./fixed/1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md). No red test is written.
- **Severity:** Low. A false green, in released code, in every version, for a rule that has another form: `notImportFrom('**/ui/index.ts')` finds the same imports.
- **Origin:** the review of [bug 1181](./fixed/1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

"Do not import your own barrel", over `import { i } from '.'` in `src/ui/dot.ts`, where `src/ui/index.ts` stands:

| the rule                                            | the answer                                                                                                                   |
| --------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `notImportFrom('.')`, and `'./'` over `from './'`   | **green, and no finding**                                                                                                    |
| `notImportFrom('..')`, and `'../'` over `from '..'` | **green, and no finding**                                                                                                    |
| `notImportFrom('../x/')` over `from '../x/'`        | the finding of [bug 1181](./fixed/1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md) |
| `notImportFrom('**/ui/index.ts')`                   | reports the import                                                                                                           |

A second form is as silent: `'../(grp)/*'` over `../(grp)/q.js`, for the parentheses are read as a pattern. The finding of
[bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) comes there only under the tsconfig of the folder itself.

## Root cause

The finding of [bug 1181](./fixed/1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md) asks each import by its letters (`from_here`, `native/crates/eess-ts-native/src/eval/by_text.rs`), and that reads no name that ends in its dots.

## Fix

Not built. `from_here` would know a name of dots alone, and offer the path of the `index` file it leads to.

## Verification

- [ ] Red test written first, through the public door: the table above.

Deferred: none
