# Bug 1181: `notImportFrom('./a*')` finds no import written `./a.css`, and says nothing

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0 and on 0.16.0, which do the same. No red test is written.
- **Severity:** High. **A false green, in released code**, in every version: a rule that forbids an import by such a glob passes, and nothing says that the glob can match no import.
- **Origin:** self-found · a test of imports with a query, 2026-12-29
- **Reported:** 2026-12-29

## Symptom

An import that leads to no source file is known by its text. `src/none.ts` holds `import './a.css'`, `src/up.ts` holds `import '../gone/a.css'`:

| the rule on the file                | the glob      | finds the import | said          |
| ----------------------------------- | ------------- | ---------------- | ------------- |
| `notImportFrom`                     | `./a.css`     | yes              | red           |
| `notImportFrom`                     | `./a*`        | **no**           | **green**     |
| `notImportFrom`                     | `./*`, `./**` | **no**           | **green**     |
| `notImportFrom`                     | `./{a,b}.css` | **no**           | **green**     |
| `notImportFrom`                     | `{./a*,x}`    | yes              | red           |
| `notImportFrom`, in `src/up.ts`     | `../gone/*`   | yes              | red           |
| `onlyImportFrom`                    | `./a*`        | **no**           | **false red** |
| `.that().importFrom(…)` as a filter | `./a*`        | **no**           | selects none  |

The same for an import with a query, which is known by its text too: `./w*` on `./w?worker`. For an import that leads to a file, `./src/w*` finds `src/w.ts`: there the glob is read from the project's
root.

## Root cause

By the answers: a leading `./` is taken off the glob, not off the text it is asked of. So `./a*` means `a*`, which holds for a path from the root and never for a text that starts with `./`. A glob with
no star is compared whole first, and `./a.css` is equal. In a glob for a file (`resideInFile('./src/*')`) the same `./` is a fault that is told (`text_fault`, `native/crates/eess-ts-native/src/eval.rs`); in one for an
import it is not.

## Fix

Not built, and to be decided: the glob is asked of the text as both are written, or it is refused as a glob for a file is. [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md), which is proposed and does not bind yet,
leaves a glob a glob and gives the question to the check for dead globs: whether it finds nothing because the code is gone, or because the glob cannot match. This one cannot match. To ask it of the
text answers what the author meant, in every row above.

## Verification

- [ ] Red test written first, through the public door: the table above.
- [ ] The rule files at hand that hold such a glob, by number, before and after.

Deferred: none
