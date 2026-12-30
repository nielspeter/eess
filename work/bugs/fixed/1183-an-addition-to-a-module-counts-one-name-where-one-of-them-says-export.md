# Bug 1183: of what a `declare module './b.js'` adds to a module, only the names with `export` count where one has it

## Status

- **State:** Fixed — 2026-12-29, on `what-export-equals-names-is-exported`: every declaration in the block counts, unless the block says what it exports.
- **Severity:** Medium. **A false green, in released code**, in eess-ts since 1.0.0: `haveMaxExports()` counts too few names in a barrel, and `exportSymbolNamed()` does not select it by such a name.
- **Origin:** the review of [bug 1165](./1165-in-a-declaration-file-what-is-exported-without-the-word-is-told-as-not-exported.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`src/b.ts` exports `own`, `src/barrel.ts` is `export * from './b.js'`, and `src/adds.ts` adds to the module:

```ts
import './b.js'
declare module './b.js' {
  export interface Added {
    a: 1
  }
  const also: 1
}
```

TypeScript exports `own`, `Added` and `also` from `barrel.ts`, and 0.16.0 counts three. eess-ts 1.2.0 counted two: `also` was missing. With `export` before both, or before neither, it counted three.

## Root cause

`block_exports` (`native/crates/eess-ts-native/src/reader/exports.rs`) took any `export` in the block for the block saying what it exports. TypeScript asks the block as it asks a declaration file, the rule of [bug 1165](./1165-in-a-declaration-file-what-is-exported-without-the-word-is-told-as-not-exported.md):
only an `export { … }`, an `export * from`, an `export =` or an `export default` of a name turns off that every declaration is exported.

## Fix

The block is asked the question the file is asked (`says_what_is_exported`, `reader/module_kind.rs`).

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-declaration-file-exports-what-it-declares.test.ts`, the five forms of an addition; two were red.
- [x] The count in 64 forms, the module and its addition in a `.ts` and in a `.d.ts`: 12 differed from 0.16.0 before, none now.

Deferred: `noUnusedExports()`, which reports no added name → [bug 1187](../1187-no-unused-exports-does-not-report-what-an-addition-to-a-module-exports.md)
