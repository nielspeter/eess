# Bug 1189: `notImportFrom('**/*.css')` finds no `import './a.css'`, and says nothing

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0 and on 0.16.0, which do the same. No red test is written.
- **Severity:** High. **A false green, in released code**, in every version: a rule that forbids stylesheets, images or a folder of them passes over every import of one, and nothing says so.
- **Origin:** self-found · the measurement of [bug 1181](./1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

`src/css.ts` holds `import './a.css'`. What a rule `modules(p).should().notImportFrom(glob)` finds of it, beside an `import './a.js'` that leads to `src/a.ts`:

| the glob                        | `./a.css`   | `./a.js` |
| ------------------------------- | ----------- | -------- |
| `**/*.css`, `**/a.css`, `*.css` | **nothing** | nothing  |
| `**/a*`, `**/src/a*`, `src/a*`  | **nothing** | finds it |
| `**`                            | **nothing** | finds it |
| `./a.css`                       | finds it    | nothing  |
| `{./a*,x}`                      | finds it    | nothing  |

The same for an import with a query (`./w?worker`) and one whose file is missing. `onlyImportFrom('**/src/**')` reports the import, which is a false red. Of 40,695 relative imports in 121 projects at hand, 307 lead to no source file.

## Root cause

By reading: an import has the names of the file it leads to, and where it leads to no source file its text alone (`import_names`, `native/crates/eess-ts-native/src/eval.rs`). A text that starts with `./` fits no glob that starts with
`**/`, a folder or a star.

## Fix

Not built. To weigh: a relative import that leads to no source file has a path all the same, the folder of its file joined with its text. Asked of that path, every row above is as for `./a.js`. A finding that is told now would come,
and one of `onlyImportFrom()` would go.

## Verification

- [ ] Red test written first, through the public door: the table above.

Deferred: none
