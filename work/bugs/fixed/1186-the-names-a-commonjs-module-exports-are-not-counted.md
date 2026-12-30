# Bug 1186: `haveMaxExports()` and `exportSymbolNamed()` see no name that a CommonJS module or an `export =` exports

## Status

- **State:** Fixed — 2026-12-29, on `what-export-equals-names-is-exported`: the rules that ask which names a file exports ask one reader.
- **Severity:** High. **A false green, in released code**, in eess-ts since 1.0.0: `haveMaxExports()` passes over every CommonJS JavaScript file, whatever it exports, and `exportSymbolNamed()` selects none.
- **Origin:** self-found · the measurement of [bug 1180](./1180-what-export-equals-or-module-exports-names-is-told-as-not-exported.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

The names `haveMaxExports()` counts, and what `noUnusedExports()` of eess-ts 1.2.0 reports in the same file:

| the file                                                           | 0.16.0 | 1.2.0 | unused by 1.2.0 |
| ------------------------------------------------------------------ | ------ | ----- | --------------- |
| `exports.a = 1` and `exports.b = 2` in `.js`                       | 2      | **0** | `a` `b`         |
| `exports.a = 1` below a `@typedef` of `T`, in `.js`                | 2      | **0** | `a` `T`         |
| `declare namespace N { const a: 1; type T = 1 }` with `export = N` | 2      | **0** | `a` `T`         |
| `module.exports = { K, g, other: 1 }` in `.js`                     | 0      | 0     | none            |

`exportSymbolNamed('a')` selects the first three in 0.16.0 and none in 1.2.0. `notHaveDefaultExport()` reports an `exports.default = 1` in 0.16.0 and not in 1.2.0. eess-ts 1.2.0 contradicts itself: one rule
reports the names as unused, and the other counts none.

0.16.0 answers 0 too for the first CommonJS module any rule asks it about, and the number above for each one after it. [Migrating to 1.0](../../../docs/migrating-to-1.0.md) says that a CommonJS module's exports are
"judged whatever rule asks first". That was true of `noUnusedExports()` alone, and is true of all four now.

In 3,000 CommonJS files of packages at hand, 1,739 counted fewer names than in 0.16.0, and so did 68 of 6,251 installed declaration files, by an `export =`.

## Root cause

These rules asked for a file's `exports` (`exports_of`, `native/crates/eess-ts-native/src/rest.rs`), which hold what an `export` or `import` declaration writes. The CommonJS names, the JSDoc types and the members of the namespace an
`export =` names stand in tables of their own, which only `unused.rs` read.

## Fix

One reader, `Facts::names_without_export` (`native/crates/eess-ts-native/src/reader/exported_names.rs`), for `noUnusedExports()`, `haveMaxExports()`, `exportSymbolNamed()` and the two rules on a default export. With one reader,
two answers of `noUnusedExports()` change too. Both were false reds:

- Through an `export *` of a module that is one namespace (`export = N`) it reported the namespace's members in the barrel. TypeScript refuses such an `export *` (TS2498), and 0.16.0 reported none.
- Of an ambient namespace with an `export { z }` it reported every declaration. Only `z` is exported, by the rule of [bug 1165](./1165-in-a-declaration-file-what-is-exported-without-the-word-is-told-as-not-exported.md).

Where an `export *` names a module that is one value, 0.16.0 counts one name, `export=`. eess-ts counts none: nothing can import that name.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/the-names-a-commonjs-module-exports-are-counted.test.ts`, each rule beside ts-morph's `getExportedDeclarations()`.
- [x] 156 files of forms beside 0.16.0: 103 differed before, 27 now. Four are the name `export=` above. One is `const d = require('./dep')` with `module.exports = d`, which 0.16.0 counts and `module.exports = require('./dep')` not. The others:
      [bug 1188](../1188-the-rules-on-exports-miss-what-export-equals-names-beside-a-namespace.md).
- [x] 3,000 CommonJS files of packages at hand: 1,739 differed from 0.16.0 before, 2 now, both by a form of [bug 1188](../1188-the-rules-on-exports-miss-what-export-equals-names-beside-a-namespace.md); no count is higher.
- [x] 6,251 installed declaration files: 71 differed before, 14 now. Ten are [bug 1188](../1188-the-rules-on-exports-miss-what-export-equals-names-beside-a-namespace.md) and two [bug 1182](../1182-under-bundler-an-import-of-x-ts-does-not-find-x-d-ts.md). The last two agree when each is asked alone: one is added to by other files
      ([bug 1187](../1187-no-unused-exports-does-not-report-what-an-addition-to-a-module-exports.md)), and in the other 0.16.0 misses three exports.

Deferred: none
