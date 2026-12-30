# Bug 1251: a package whose types stand in `@types/<name>` behind `exports` is not found from an ES module

## Status

- **State:** Fixed — 2026-12-30, on `a-package-typed-by-at-types-is-found-from-an-es-module`: a declaration that `exports` names is taken as it is named.
- **Severity:** High. **A false green, in released code**, in eess-ts 1.0.0 to 1.4.0: `extend('Component')` finds no class that extends React's `PureComponent`, and a glob on the path of the types finds no import. 0.16.0 found both, so it came with the native engine.
- **Origin:** self-found · a check of the published packages, 2026-12-30
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

`"type": "module"`, `@types/react@19`, `import { PureComponent } from 'react'`, `class Card extends PureComponent`:

| the settings                                  | the path of the import    | `extend('Component')` |
| --------------------------------------------- | ------------------------- | --------------------- |
| `nodenext` or `node16`, an ES module          | **none**                  | **finds nothing**     |
| `nodenext`, a CommonJS file                   | `@types/react/index.d.ts` | found                 |
| `bundler`, `node10`                           | `@types/react/index.d.ts` | found                 |
| `nodenext`, an ES module, `exports` taken out | `@types/react/index.d.ts` | found                 |

`notImportFrom('react')` was right: it asks by the name that is written. A package with its own types was found as well.

## Root cause

In ES module mode the engine follows TypeScript's resolver itself (`native/crates/eess-ts-native/src/project/esm.rs`). It asks the resolver for the file that `exports` names, and says which extensions may stand in the place of the one that is written. The resolver knows a file by its last extension, so `index.d.ts` is `index.d` with `.ts`.
For a package's own types the list was `.ts`, `.tsx`, `.d.ts`, and `.ts` gives the file back. Under `@types` declarations alone are looked for, so the list was `.d.ts`, and what was looked for was `index.d.d.ts`. TypeScript takes a declaration as it is named (`loadFileNameFromPackageJsonField`).

## Fix

Where declarations alone are looked for, the extension as it is named is tried too, for `.ts`, `.mts` and `.cts`. What that finds beside a declaration was left out already. The other passes ask as before.

## Verification

- [x] Red test written first, through `rule.violations()`: `packages/ts/tests/a-package-typed-under-at-types-is-found-from-an-es-module.test.ts`. Seven settings; in each, thirteen imports lead where TypeScript 5.9 says, asked in the test itself; and `extend('Component')` by a class two steps up. 7 of its 15 tests were red before.
- [x] Among them: `react` installed beside its types, with JavaScript and no types; a scoped name; a subpath; one that `exports` does not list; a `.mts` file of a CommonJS project; an `import()` in a CommonJS file; `exports` that gives `import` nothing; `types@<=5.0`; `.d.mts` and `.d.cts`; a source file, which is not taken.
- [x] Each line of the fix taken out turns the test red, and so does leaving out what it finds beside a declaration.
- [x] Every `@types` package with `exports` in 25 projects, 9 versions of 6 packages (`react`, `react-dom`, `pg`, `markdown-it`, `linkify-it`, `mdurl`), each name that it exports, from five kinds of file: 108 imports have a path that had none, each the one TypeScript gives. None is gone or missed.
- [x] The 6,968 imports of a package in 108 configurations of those projects: none changes. None of them has an ES module under `nodenext` or `node16` with such a package.

What the comparison found beside it is [bug 1252](../1252-where-the-first-condition-of-exports-names-no-file-an-import-has-no-path.md).

Deferred: none
