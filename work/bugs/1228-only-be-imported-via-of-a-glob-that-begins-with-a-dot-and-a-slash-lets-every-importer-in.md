# Bug 1228: `onlyBeImportedVia('!./src/old/**')` lets every importer in, and says nothing

## Status

- **State:** Draft
- **Severity:** Medium. **A false green**, in released code. No use of it is known.
- **Origin:** taken out of [bug 1224](./fixed/1224-only-be-imported-via-of-a-folder-with-no-stars-lets-every-importer-in.md), whose table had it beside a folder with no stars
- **Reported:** 2026-12-30

## Symptom

`src/infra/db.ts` is imported by `src/app/order.ts` and by two files in `src/old`. On eess-ts 1.4.0:

| the rule about `src/infra/db.ts`               | the answer                 |
| ---------------------------------------------- | -------------------------- |
| `onlyBeImportedVia('!src/old/**')`             | found 2                    |
| `onlyBeImportedVia('!./src/old/**')`           | **found 0**                |
| `onlyBeImportedVia('!../src/old/**')`          | **found 0**                |
| `onlyBeImportedVia('src/**', '!./src/old/**')` | **found 0**                |
| `onlyBeImportedVia('./src/app/**')`            | found 3: red, the safe way |

**What to write today:** the path from the project's folder, `'!src/old/**'`.

## Root cause

The glob is asked of the path of the file that imports, and no path starts with `./`. So the glob matches no file, and with its `!` it matches each. For what is imported `./` has a meaning, the text that an import is written with. A file that imports has no such text.

## Fix

Not decided. A selector says it already: `resideInFile('./src/app/**')` fails with "a "./" segment never occurs in an absolute file path — remove it". That finding asks only what selects. No such glob can match a file in any project, so nothing has to be looked up.

## Verification

- [ ] Red test written first, through the public door.
