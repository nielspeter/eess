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

The same for an import with a query, which is known by its text too: `./w*` on `./w?worker`.

**An import that leads to a file is missed as well**, which is nearly every import. It is known by its path, not by its text, so `./a*` and `../a*` do not find `./a.js` or `../a.js` from `src/`, and `./a.js` in full does not
find it either. A `./` glob finds one only where it happens to fit from the project's root: `./src/w*` finds `src/w.ts`.

## Root cause

By the answers: a leading `./` is taken off the glob, not off the text it is asked of. So `./a*` means `a*`, which holds for a path from the root and never for a text that starts with `./`. A glob with
no star is compared whole first, and `./a.css` is equal. In a glob for a file (`resideInFile('./src/*')`) the same `./` is a fault that is told (`text_fault`, `native/crates/eess-ts-native/src/eval.rs`); in one for an
import it is not.

## Fix

Not built, and to be decided. Measured on 40,695 relative imports in 121 projects at hand, of which 99 % lead to a file. For each distinct target, the glob a person would write to forbid it (`./name*`, `../name*`) was asked of
the import it was written for:

| what is done with the glob                                                 | `./name*`, leads to a file | `./name*`, by text | `../name*`, leads to a file | `../name*`, by text | silent |
| -------------------------------------------------------------------------- | -------------------------- | ------------------ | --------------------------- | ------------------- | ------ |
| today                                                                      | 62 of 5,354                | 0 of 102           | 0 of 6,682                  | 112 of 112          | 99 %   |
| **A.** asked of the text as both are written, where only the text is known | 62                         | 102                | 0                           | 112                 | 98 %   |
| **A2.** the same for an import that leads to a file                        | 5,354                      | 102                | 6,682                       | 112                 | none   |
| **B.** refused, as a glob for a file is                                    | told                       | told               | told                        | told                | none   |

- **A** leaves the silence where nearly all imports are.
- **A2** makes a glob mean something else in each folder: in a sample of 684 such globs, 17 also found an import of another file with the same text.
- **B** says it at once, in the words `resideInFile('./src/*')` is refused with, and the author writes `**/name*`. It also refuses what works today, `./a.css` in full and `../gone/*`. For an import that leads to no source file there is no
  other glob to write until [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md) is mended.

B, after [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md), leaves the fewest surprises: one way to read a glob, for files and imports alike, and no silence. None of the 154 import globs in the 49 rule files at hand starts with a dot, so what turns red there is nothing.
[ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md), which is proposed and does not bind yet, leaves a glob a glob and asks whether it finds nothing because the code is gone, or because
the glob cannot match.

## Verification

- [ ] Red test written first, through the public door: the table above.
- [x] The rule files at hand that hold such a glob: none of 49.

Deferred: none
