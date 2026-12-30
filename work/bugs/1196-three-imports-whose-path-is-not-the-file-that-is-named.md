# Bug 1196: a package whose types lie elsewhere, and three other imports, have a path that is not what they name

## Status

- **State:** Draft. Reproduced after the fix of [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md). No red test is written.
- **Severity:** High since 2026-12-30, for the packages (below): a false green in released code, for a rule that this repository's documentation gives as its example. The three first reported are Low: each is a false green for a glob on the file's name; the first is as in 1.2.0, the others are rare names.
- **Origin:** the review of [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

| the import                                             | its path         | what no longer finds it               |
| ------------------------------------------------------ | ---------------- | ------------------------------------- |
| `./typed.css` beside `typed.css.d.ts`, under `bundler` | `typed.css.d.ts` | `**/*.css`                            |
| `./a#b.css`, where `a#b.css` stands                    | `a`              | `**/*.css`                            |
| `./` and `../x/`, where no `index` file stands         | ends in `/`      | `**/ui` and `src/ui`, not `src/ui/**` |

**A package banned by its folder (added 2026-12-30, measured on eess-ts 1.3.0 as released).** `src/a.ts` imports four installed packages, under `bundler`, `node16` and `bundler` with `allowJs`, with one answer in all three:

| the package                                      | `notImportFrom('express')` | `notImportFrom('**/node_modules/express/**')` | its path                                 |
| ------------------------------------------------ | -------------------------- | --------------------------------------------- | ---------------------------------------- |
| `zod`, with types of its own                     | found                      | found                                         | `node_modules/zod/index.d.cts`           |
| `express` and `bcryptjs`, with `@types/…` beside | found                      | **not found**                                 | `node_modules/@types/express/index.d.ts` |
| `lodash`, with no types installed                | found                      | **not found**                                 | none                                     |

`docs/modules.md` and `docs/slices.md` both teach `notImportFrom('**/node_modules/express/**')`, and `express` has its types in `@types/express`. A real project bans a dropped package so, in two rules, and neither can find it. It is not [bug 0349](./fixed/0349-a-path-shaped-dependency-ban-passes-silently-under-pnpm-and-yarn.md) again: npm's own layout has it, and no folder with a dot is on the way.

## Root cause

The first is the file that the resolver gives, a declaration file. The second takes what follows a `#` for a fragment, as a bundler does with `./a.svg#icon`. The third keeps the slash of the import. A package with its types in `@types` is the first case again: the resolver gives the declaration file, and the import is known by that path alone. For a package with no types TypeScript's resolver gives its JavaScript file (`node_modules/lodash/lodash.js`), and eess-ts keeps no path.

## Fix

Not designed. The first wants a decision: whether an import is known by the file it names, by its declaration file, or by both. The same decision settles the packages, and `node_modules/<name>` as well as `node_modules/@types/<name>` is what it has to give (`@types/scope__name` for a scoped one). The packages are the larger half and need nothing of the other three: whoever takes them up gives them a record of their own.

## Verification

- [ ] Red test written first, through the public door: both tables above.
- [ ] The example in `docs/modules.md` and `docs/slices.md` finds an import of `express`, or is another example.

Deferred: none
