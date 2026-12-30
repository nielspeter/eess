# Bug 1253: an import of untyped JavaScript has the package's root declaration as its path

## Status

- **State:** Draft. Counted on the engine of `@nielspeter/eess-ts` 1.4.0 (`eess-binding` 1.5.0) with the fix of [bug 1252](./fixed/1252-where-the-first-condition-of-exports-names-no-file-an-import-has-no-path.md), TypeScript 5.9, Node 24. No red test is written.
- **Severity:** Low. A ban on the package's path is right either way. Wrong is what is read of the file: `extend()` and `implement()` may find a class in a declaration that says nothing of the module.
- **Origin:** self-found · [bug 1252](./fixed/1252-where-the-first-condition-of-exports-names-no-file-an-import-has-no-path.md), the comparison with TypeScript over installed packages, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`playwright/lib/reporters/list` is JavaScript, with no declaration. TypeScript finds the JavaScript, and says that the module has no types. The engine gives the import the path `playwright/index.d.ts`.

Of 8,792 names that 1,457 installed packages export:

| asked from      | such names | packages | the most                                                         |
| --------------- | ---------: | -------: | ---------------------------------------------------------------- |
| a CommonJS file |        195 |       34 | `playwright` 45, `prettier` 42, `playwright-core` 29, `axios` 14 |
| `bundler`       |        200 |       32 | the same                                                         |
| an ES module    |          0 |        0 |                                                                  |

Beside them, 634 names of a `.json` file (`…/package.json`) have a path in CommonJS and under `bundler` where TypeScript has none without `resolveJsonModule`. A rule that bans the file is right to find it.

## Root cause

By reading. Where the resolver finds JavaScript with no declaration beside it, `root_declaration` (`native/crates/eess-ts-native/src/project.rs`) gives the `index.d.ts` in the package's folder. TypeScript reads that file for the package's own name alone, and since [bug 1252](./fixed/1252-where-the-first-condition-of-exports-names-no-file-an-import-has-no-path.md) the engine finds it there by TypeScript's rule.

## Fix

Not designed. Without `root_declaration` such an import has no path, and `notImportFrom('**/node_modules/playwright/**')` goes quiet over it. The JavaScript itself as the path would keep that finding, and no class would be read from a declaration that is not the module's. TypeScript holds no such file without `allowJs`, so what else asks for the path has to be read first.

## Verification

- [ ] Red test written first: a class that extends what an untyped file exports, beside a root `index.d.ts` that has a class of that name.
- [ ] No ban on a package's path goes quiet over the names above.
