# Bug 1165: in a declaration file, what is exported without the word `export` is told as not exported

## Status

- **State:** Draft. Reproduced through the public door on this tree and on 1.1.0; 0.16.0 and TypeScript say otherwise. No red test is written.
- **Severity:** High. **A false green, in released code**: `areExported()` leaves such declarations out of a rule, and `noUnusedExports()` passes over them.
- **Origin:** the review of [bug 1160](./fixed/1160-functions-holds-no-exported-function-or-method-of-a-d-cts-or-d-mts-file.md), 2026-12-29
- **Reported:** 2026-12-29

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
exported, unless the file holds an `export { … }`, an `export =` or an `export default` of an expression. With `export {}` at its end only `f` is.

| asked                                                | 0.16.0       | 1.1.0 and this tree |
| ---------------------------------------------------- | ------------ | ------------------- |
| `functions(p).that().areExported()`                  | `f`, `g`     | `f`                 |
| `functions(p).that().areNotExported()`               | none         | **`g`**             |
| `types(p).that().areExported()`                      | `I`, `T`     | **none**            |
| `classes(p).that().areExported()`                    | `K`          | **none**            |
| `noUnusedExports()`, nothing of the file being used  | six findings | **one, `f`**        |
| `getExportedDeclarations()` in a function of its own | all six      | all six             |

A file with `export {}` at its end, one that is no module, and a `.ts` file are right in each.

## Root cause

By reading: what a file exports is decided in several places, each from the word `export` and the names in an `export { … }`: `functions.rs`, the reader's
facts of a class and a type (`rest.rs`), `unused.rs` and `called/adapters.rs` (`native/crates/eess-ts-native/src/`). The one that knows the rule, `exported.rs`, answers `getExportedDeclarations()` alone.

## Fix

Not built. One question for all of them, asked of the file: whether it exports what it declares (a declaration file, a module, with no `export` list or
assignment: TypeScript's `setExportContextFlag`), and then the same answer for each declaration at the top. The body of a `declare namespace` and a `declare module 'x'` has the same rule and is to be asked too.

An accepted finding of `areNotExported()` on such a declaration goes, and findings of `areExported()` and `noUnusedExports()` come, once.

## Verification

- [ ] Red test written first, through the public door: the table above, and the same file with `export {}`.
- [ ] `ts-findings.mjs` with a rule over what is exported, over the installed declaration files.

Deferred: none
