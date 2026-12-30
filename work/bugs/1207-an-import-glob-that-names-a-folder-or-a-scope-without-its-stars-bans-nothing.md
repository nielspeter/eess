# Bug 1207: an import glob that names a folder or a scope, without `/**`, bans nothing

## Status

- **State:** Draft. Reproduced through the public door on `@nielspeter/eess-ts` 1.3.0 as released (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, TypeScript 5.9, Node 24). No red test is written.
- **Severity:** High. **A false green**, in released code. `notImportFrom('src/infra')` over a project that has the folder `src/infra` examines the module, finds nothing and passes while the module imports from that folder. It is no slip of the hand: `resideInFolder('src/infra')`, in the same rule, takes the folder written so. A real project has the second form, a scope alone, in one call of eight.
- **Origin:** self-found · the comparison of eess-ts and eess-py, and a count of 175 globs in the rules of four projects, 2026-12-30 ([spike 1206](../spikes/1206-a-target-that-names-nothing.md))
- **Reported:** 2026-12-30

## Symptom

`src/app/order.ts` has `import { db } from '../infra/db.js'`, and `src/infra/db.ts` is there. A module of `src/pkg` imports `@nielspeter/eess-ts`:

| the rule                                                                                            | the answer                             |
| --------------------------------------------------------------------------------------------------- | -------------------------------------- |
| `notImportFrom('src/infra/**')`, `('src/infra/*')`                                                  | examined 1, found 1                    |
| `notImportFrom('src/infra')`, `('src/infra/')`, `('**/infra')`, `('**/infra/')`, `('**/src/infra')` | **examined 1, found 0**                |
| `notImportFrom('src/legacy/**', 'src/infra')`                                                       | **examined 1, found 0**                |
| `onlyHaveTypeImportsFrom('src/infra')`                                                              | **examined 1, found 0**                |
| `onlyImportFrom('src/infra')`                                                                       | examined 1, found 1: red, the safe way |
| `notImportFrom('@nielspeter/**')`, `('@nielspeter/*')`                                              | examined 1, found 1                    |
| `notImportFrom('@nielspeter')`, `('@nielspeter/')`, `('**/@nielspeter')`                            | **examined 1, found 0**                |

`eess-ts check` exits 0, and `eess-ts doctor` names neither.

eess-py says it, and says what to write: `not_import(files("app"))` fails with "this rule's target files("app") names no file: it names a folder, and a glob matches files: write 'app/\*\*'" (eess-py 1.1.2). `strictBoundaries()` says it of its own `shared` option.

## Root cause

An import is asked by the file that it leads to and by its text, and a folder is neither. The finding of [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) asks the project and one place on disk what a condition's glob names, but only where a level of the glob can be misread. A plain folder's name cannot be, so it is not asked. A scope is no module: no import is written `from '@nielspeter'`.

**Where a folder's name does find an import.** Under a `baseUrl` or an alias, `import { db } from 'src/infra'` has the text `src/infra`, and `notImportFrom('src/infra')` finds it. So does `'**/infra'` with `from '@/infra'`. The same rules pass over `from 'src/infra/db'`. So a folder's name is not wrong by itself: it is wrong where no import of the project is written so.

## Fix

Not built. The finding of [bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) is the place for it, with eess-py's words and the glob to write. Two cases, decided by a fact and not by a guess at what was meant:

- the glob is met by a folder that is there, by no file, and by no import of the project: "names a folder, and an import leads to a file: write `src/infra/**`";
- the glob's text is `@name` and nothing more: "is a scope, and no module: write `@nielspeter/**`". It needs no disk.

A folder that is **not** there is another question, which [spike 1206](../spikes/1206-a-target-that-names-nothing.md) answers. A check that was green can turn red, so the changeset says so; by `RELEASING.md` that is no break.

Its kin among rules of absence is [bug 1042](./1042-a-glob-whose-text-can-never-match-passes-a-rule-of-absence.md).

## Verification

- [ ] Red test written first, through the public door: the table above, `notImportFromWithOptions()` with it, and one row for each import that a folder's name does find.
