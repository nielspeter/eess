# Bug 1180: what `export =`, `module.exports` or `exports.x` names is told as not exported

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0; 0.16.0 answers otherwise. No red test is written.
- **Severity:** High. **A false green, in released code**, in eess-ts since 1.0.0: in a CommonJS JavaScript file, `functions()`, `classes()` and `types()` with `areExported()` select nothing, so a rule over what is
  exported passes over the whole file.
- **Origin:** self-found · the fix of [bug 1165](./fixed/1165-in-a-declaration-file-what-is-exported-without-the-word-is-told-as-not-exported.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

A file that declares `class K { m() {} }`, `function g() {}`, `const c = () => 1` and, in TypeScript, `interface I`, and ends in one of these lines. Selected by `areExported()`:

| the last line                           | 0.16.0                         | 1.2.0    |
| --------------------------------------- | ------------------------------ | -------- |
| `module.exports = { K, g, c }` in `.js` | functions `g` `K.m`, class `K` | **none** |
| `module.exports = K` in `.js`           | function `K.m`, class `K`      | **none** |
| `exports.g = g` and `exports.K = K`     | functions `g` `K.m`, class `K` | **none** |
| `export = K` in `.ts` and `.d.ts`       | function `K.m`, class `K`      | **none** |
| `export = g`                            | function `g`                   | **none** |
| `export = I`                            | type `I`                       | **none** |
| `export { g, K }`                       | functions `g` `K.m`, class `K` | the same |

`areNotExported()` selects them instead, and `beExported()` reports them, which is a false red. `noUnusedExports()` and `haveMaxExports()` say the same in both versions, but for one form: where `export = N` names a namespace, 0.16.0 counts the names in it and 1.2.0 counts none. 94 of 6,251 declaration files of packages at hand differ from 0.16.0 by an `export =`.

Two forms 0.16.0 does not know either: `module.exports = { Other: K }`, which exports `K` by another name, and `exports.g = function g() {}`.

## Root cause

By reading: a name counts as exported where an `export { … }` or an `export default` names it (`exported_names` in `functions.rs` and `called/adapters.rs`, the `local` of an export in `eval_rest.rs`,
`native/crates/eess-ts-native/src/`). An `export =` and the CommonJS forms are read into tables of their own (`commonjs`, `reader/commonjs.rs`), which these do not ask.

## Fix

Not built. The names those tables hold are to count as the names of an `export { … }` do.

## Verification

- [ ] Red test written first, through the public door: the table above.
- [ ] CommonJS files at hand, before and after.

Deferred: none
