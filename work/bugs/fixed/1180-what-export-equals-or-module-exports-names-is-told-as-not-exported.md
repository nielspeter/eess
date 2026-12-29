# Bug 1180: what `export =`, `module.exports` or `exports.x` names is told as not exported

## Status

- **State:** Fixed — 2026-12-29, on `what-export-equals-names-is-exported`: what an `export =` or a CommonJS assignment names counts as what an `export { … }` names.
- **Severity:** High. **A false green, in released code**, in eess-ts since 1.0.0: in a CommonJS JavaScript file, `functions()`, `classes()` and `types()` with `areExported()` select nothing, so a rule over what is
  exported passes over the whole file.
- **Origin:** self-found · the fix of [bug 1165](./1165-in-a-declaration-file-what-is-exported-without-the-word-is-told-as-not-exported.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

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

`areNotExported()` selects them instead, and `beExported()` reports them, which is a false red. The same holds of `isExported()` on a function a rule wraps itself (`fromFunctionDeclaration()`,
`collectFunctions()`).

A UMD bundle declares its classes inside a function, and `exports.K = K` in it exports the class; 0.16.0 says so, and 1.2.0 did not.

The names a module exports, which `haveMaxExports()` counts, are another bug: [bug 1186](./1186-the-names-a-commonjs-module-exports-are-not-counted.md).

## Root cause

By reading: a name counted as exported where an `export { … }` or an `export default` named it (`exported_names` in `functions.rs` and `called/adapters.rs`, the `local` of an export in `eval_rest.rs`,
`native/crates/eess-ts-native/src/`). An `export =` and the CommonJS forms were read into tables of their own (`commonjs`, `reader/commonjs.rs`), which these did not ask.

## Fix

One question for the readers of what is exported (`native/crates/eess-ts-native/src/reader/exported_names.rs`): the names in `export { … }`, `export default` and `export =`, and in a JavaScript file with no import and no export those
the CommonJS assignments name (`Read::named`, `reader/commonjs.rs`). The assignments are read as TypeScript's binder makes aliases of them:

- `exports.a = g`, `module.exports.a = g`, each with a literal key in brackets too, `module.exports = K`, and `module.exports = { K, g }` where every property is shorthand; at any depth.
- Of several for one name, the last that names something decides. A value beside them (`exports.g = void 0`) changes nothing.
- `module.exports = { K, x: 1 }`, `module.exports = { Other: K }`, `exports.g = function g() {}` and `Object.defineProperty(exports, …)` export no declaration, as in 0.16.0.

The arrow function in `const c = () => 1` is not told as exported by any name, not by `export { c }` either: ts-morph asks its statement for the word.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/what-export-equals-names-is-exported.test.ts`, 34 tests against ts-morph's own `isExported()`; 23 were red.
- [x] 202 forms beside 0.16.0: none differs, but for an ES module in a `.cjs` file, which eess-ts refuses to read, as before.
- [x] 3,000 CommonJS files of packages at hand: 3,602 selections in 1,323 files differed from 0.16.0 before, none now, and no answer changed that agreed before.
- [x] 6,251 installed declaration files: 100 declarations in 64 files that were told as not exported are now, each as in 0.16.0 but the one below, and none the other way. The names these files export were counted wrong too: [bug 1186](./1186-the-names-a-commonjs-module-exports-are-not-counted.md).

One answer differs from 0.16.0 on purpose: where another file adds to the module (`declare module 'dayjs'`), 0.16.0 tells the first overload of the function that `export =` names as not exported, and the others as
exported. Without the other file it tells all three as exported, as eess-ts does now in both cases.

Deferred: none
