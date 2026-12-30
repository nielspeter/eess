# Bug 1184: a class written `export class` in a `declare global` counts as exported by its file

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0 and on 0.16.0, which say the same, as ts-morph does. No red test is written.
- **Severity:** Low. `classes().that().areExported()` selects a class that no import can name, so a rule on exported classes judges one more. Nothing passes that should fail.
- **Origin:** the review of [bug 1165](./fixed/1165-in-a-declaration-file-what-is-exported-without-the-word-is-told-as-not-exported.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

```ts
export {}
declare global {
  export class InGlobal {}
  class Bare {}
}
```

`classes(p).that().areExported()` selects `InGlobal`, and `areNotExported()` selects `Bare`. TypeScript exports neither from the file: what stands in a `declare global` is every file's. `noUnusedExports()` and
`haveMaxExports()` leave both out since [bug 1165](./fixed/1165-in-a-declaration-file-what-is-exported-without-the-word-is-told-as-not-exported.md). `types()` and `functions()` do not take in what stands in such a block.

## Root cause

By reading: a class's `export` is read from the word (`exported_starts`, `native/crates/eess-ts-native/src/rest.rs`), wherever the class stands. ts-morph's `isExported()` does so too.

## Fix

Not built, and to be decided: to follow TypeScript, or to stay with ts-morph's `isExported()`, which a rule's own function reads.

## Verification

- [ ] Red test written first, through the public door: the file above.

Deferred: none
