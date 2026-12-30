# Bug 1254: an import inside an ES module package is asked as a CommonJS one

## Status

- **State:** Fixed — 2026-12-30, on `a-file-of-a-package-is-asked-in-its-own-mode`: a file outside the project asks for a package in its own mode. It was so in `@nielspeter/eess-ts` 1.4.0 (`eess-binding` 1.5.0) and before.
- **Severity:** Medium. **A false green, in released code**, under `node16` and `nodenext`: `extend()` misses a class whose base is reached through two packages, where the second exports for `import` alone. Rare: see the count.
- **Origin:** self-found · [bug 1252](./1252-where-the-first-condition-of-exports-names-no-file-an-import-has-no-path.md), a test of a class whose base is two packages away, 2026-12-30
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

`nodenext`, `"type": "module"` in the project and in both packages:

```ts
// node_modules/base: "exports": { "import": { "types": "./index.d.ts" } }
export declare class Component {}
export declare class PureComponent extends Component {}

// node_modules/through/index.d.ts
export { PureComponent } from 'base'

// src/card.ts
import { PureComponent } from 'through'
export class Card extends PureComponent {}
```

TypeScript accepts it. `extend('Component')` did not find `Card`. It did where `Card` imports from `base` itself.

Under `bundler`, a package's file asks as an ES module does, but for a `.cts` file or one whose `package.json` says `commonjs`. Such a file asks for `require` in TypeScript, and asked for `import` here.

## Root cause

The imports of the project's files are resolved in the mode of each file. A file outside the project was asked by `judging::resolve` (`native/crates/eess-ts-native/src/judging.rs`), which gave no mode, and that is CommonJS's under `node16` and `nodenext`. So `base` was asked for `require`, and has nothing there.

## Fix

`judging::resolve` asks in the mode of the file that writes the import, `project::file_mode`: by its extension and the nearest `package.json`, as for a file of the project.

One more answer is TypeScript's now. Under `node16` and `nodenext` with a `baseUrl`, an ES module cannot import a folder by its name: `import 'src/shared'` finds no `index.ts`. So `notImportFrom('src/shared')` can catch nothing there, and eess says so, as it does without a `baseUrl` ([bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md)). It is asked for the first file of the project.

## The count

Of 3,029 installed packages, 1,045 have declarations that are ES modules, with 9,931 imports of other packages in them. TypeScript answers 1,919 of these otherwise for `import` than for `require`:

| asked for `require`            | imports | packages | of a base, or exported again |
| ------------------------------ | ------- | -------- | ---------------------------- |
| no file                        | 21      | 7        | 6, in `@humanfs/node`        |
| another file                   | 1,891   | 206      | 546                          |
| a file where `import` has none | 7       | 2        | 0                            |

The other file is nearly always a copy: of 91 pairs of files where a base or a re-export is asked for, 89 have the same classes with the same bases. The two others are the CommonJS files of `vite` and `vitest`, which say nothing of the classes.

I looked for a package at hand whose rule changes its verdict, by `vitest` on `vite` and by `@humanfs/node`, and found none: the name of the lost base is still read from the clause. What was lost is what stands above it.

## Limits

- **An attribute.** `import type … from 'x' with { 'resolution-mode': 'require' }` in a package's file is asked in the file's mode, not in the attribute's. Two packages of the 3,029 write one, 15 times: `typescript` and `@ts-morph/common`.

## Verification

- [x] Red test written first, through `rule.violations()`: `packages/ts/tests/a-file-of-a-package-is-asked-in-its-own-mode.test.ts`. Ten packages stand between a class and its base, as ES modules and as CommonJS, by `type` and by extension, that export again and that extend, and one with other types for `import` than for `require`. TypeScript's checker says which classes stand above. Eight of its 12 tests were red.
- [x] `extend()`, `implement()` and `extendType()` over the 31 configurations at hand under `node16` or `nodenext` take as long as before.
- [x] Three breaks, each red: no mode, as before (8 tests); no `package.json` read (7); every file of a package an ES module (7)

Deferred: none
