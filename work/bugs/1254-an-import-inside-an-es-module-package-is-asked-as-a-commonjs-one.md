# Bug 1254: an import inside an ES module package is asked as a CommonJS one

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.4.0 (`eess-binding` 1.5.0) and on the engine with the fix of [bug 1252](./fixed/1252-where-the-first-condition-of-exports-names-no-file-an-import-has-no-path.md), TypeScript 5.9, Node 24. No red test is written.
- **Severity:** Medium, not counted. **A false green, in released code**, under `node16` and `nodenext`: `extend()` misses a class whose base is reached through two packages, where the second exports for `import` alone.
- **Origin:** self-found · [bug 1252](./fixed/1252-where-the-first-condition-of-exports-names-no-file-an-import-has-no-path.md), a test of a class whose base is two packages away, 2026-12-30
- **Reported:** 2026-12-30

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

TypeScript accepts it. `extend('Component')` does not find `Card`. It does where `Card` imports from `base` itself.

## Root cause

By reading. The imports of the project's files are resolved in the mode of each file. A file outside the project is asked by `judging::resolve` (`native/crates/eess-ts-native/src/judging.rs`), which gives no mode, and that is CommonJS's under `node16` and `nodenext`. So `base` is asked for `require`, and has nothing there.

## Fix

Not designed. `project::file_mode` says the mode of a file by its name and the nearest `package.json`. The four calls of `judging::resolve` know the file.

## Verification

- [ ] Red test written first, through the public door: the example, and the same through `require` in a CommonJS package.
- [ ] A package that has other types for `import` than for `require`, as TypeScript reads it.
