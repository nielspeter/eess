# Bug 1165: in a declaration file, what is exported without the word `export` is told as not exported

## Status

- **State:** Fixed — 2026-12-29, on `a-declaration-file-exports-what-it-declares`: such a file is judged as if `export` stood before each declaration at its top.
- **Severity:** High. **A false green, in released code**, in eess-ts since 1.0.0: `areExported()` leaves such declarations out of a rule, `haveMaxExports()` counts too few, and `noUnusedExports()` passes over them.
- **Origin:** the review of [bug 1160](./1160-functions-holds-no-exported-function-or-method-of-a-d-cts-or-d-mts-file.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`open.d.ts`, a module, where one of the declarations says `export`:

```ts
export function f(): number
declare function g(): void
interface I {
  a: 1
}
declare const c: number
declare class K {}
type T = 1
```

TypeScript's checker exports all six from it (`getExportsOfModule`: `f g I c K T`): in a declaration file that is a module every declaration at the top is
exported, unless the file says itself what it exports.

| asked                                                                   | 0.16.0       | 1.0.0 to 1.2.0    | now          |
| ----------------------------------------------------------------------- | ------------ | ----------------- | ------------ |
| `functions(p).that().areExported()`                                     | `f`, `g`     | **`f`**           | `f`, `g`     |
| `functions(p).that().areNotExported()`                                  | none         | **`g`**           | none         |
| `types(p).that().areExported()`                                         | `I`, `T`     | **none**          | `I`, `T`     |
| `classes(p).that().areExported()`                                       | `K`          | **none**          | `K`          |
| `haveMaxExports(5)`                                                     | red, 6 names | **green, 1 name** | red, 6 names |
| `noUnusedExports()`, nothing of the file being used                     | six findings | **one, `f`**      | six findings |
| `class Two extends open.K {}`, the file imported whole: `extend('K')`   | holds        | **does not**      | holds        |
| `getExportedDeclarations()` and `isExported()` in a function of its own | all six      | all six           | all six      |

**Which files.** Asked of ts-morph and of TypeScript in 20 forms, `.d.ts`, `.d.mts` and `.d.cts` alike:

- An `import` alone makes the file a module, and so each declaration exported. An `import x = N.y` does not, and is an alias that only its own `export` exports.
- `export { … }`, `export { x } from`, `export * from`, `export * as ns from`, `export =` and `export default` of an expression turn it off. `export default` before a function, a class or
  an interface, `export import` and `export as namespace` do not.
- A member of a `declare namespace` or a `declare module 'x'` is never exported to `isExported()` without its own `export`, so nothing changes there.

## Root cause

What a file exports was read in four places, each from the word `export` and the names in an `export { … }`: the export table (`reader/exports.rs`), a type's and a class's facts (`rest.rs`),
`functions.rs`, and the functions `eess-ts` exports for a caller's own use (`called/adapters.rs`), all in `native/crates/eess-ts-native/src/`. The one that knew the rule, `exported.rs`, answers
`getExportedDeclarations()` alone.

## Fix

`exports_what_it_declares` (`reader/module_kind.rs`) asks the one question of the file, as TypeScript's binder does (`setExportContextFlag`), and each of the four takes a declaration at the top of such
a file for one with `export` before it.

**And what stands in a `declare global`** is every file's, and no export of the one it is written in. The export table did not know that block, so `noUnusedExports()` and `haveMaxExports()` took an `export interface Window` in one for an export of the file, in a
`.ts` file too: a false red since 1.0.0 that this change would have made worse. It counts as `declare module 'x'` does now.

**Decided: `noUnusedExports()` differs from 0.16.0 here, on purpose.** It says of `g` that no other file references it though another imports it. TypeScript's own search for references finds none of a
declaration exported without the word, and finds them once the word stands there. eess-ts looks for itself and finds them in both, so what is used is not reported.

An accepted finding of `areNotExported()` on such a declaration goes, and findings of `areExported()`, `haveMaxExports()` and `noUnusedExports()` come, once.

**Found beside it:** what is exported by `export =`, `module.exports` and `exports.x` is told as not exported too, in every file: [bug 1180](../1180-what-export-equals-or-module-exports-names-is-told-as-not-exported.md).

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-declaration-file-exports-what-it-declares.test.ts`. Seven forms of an open file and seven of a closed one, each held to ts-morph; the unused
      exports held to the same file with `export` written out; the three extensions; a base class imported whole; the functions a caller wraps itself; `declare global`. 21 of its 31 tests were red, and the ten that hold what stays were green.
- [x] A unit test of the one question over 23 forms, each asked of TypeScript's checker first.
- [x] 6,251 installed declaration files, `areExported()`, `areNotExported()` and `haveMaxExports()` before and after: 47 change, 363 functions, types and classes from not exported to exported and none back, and every changed answer is 0.16.0's. 97 still differ from 0.16.0: 94 by an `export =` ([bug 1180](../1180-what-export-equals-or-module-exports-names-is-told-as-not-exported.md)), two by [bug 1182](../1182-under-bundler-an-import-of-x-ts-does-not-find-x-d-ts.md), and one where 0.16.0 counts no export in a file that has three. `noUnusedExports()` was not asked of them.

Deferred: `export =` and CommonJS → [bug 1180](../1180-what-export-equals-or-module-exports-names-is-told-as-not-exported.md)
