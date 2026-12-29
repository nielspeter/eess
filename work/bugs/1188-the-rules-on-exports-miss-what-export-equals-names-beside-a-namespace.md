# Bug 1188: the rules on exports miss what an `export =` names beside a namespace, and `exports` under another name

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0; 0.16.0 answers otherwise. No red test is written.
- **Severity:** Medium. **A false green, in released code**, in eess-ts since 1.0.0, in forms that are rare: 2 of 3,000 CommonJS files and 10 of 6,251 declaration files of packages at hand.
- **Origin:** self-found · the measurement of [bug 1186](./fixed/1186-the-names-a-commonjs-module-exports-are-not-counted.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

`noUnusedExports()`, `haveMaxExports()` and `exportSymbolNamed()` see none of these names. 0.16.0 sees each:

| the file                                                                         | the names    |
| -------------------------------------------------------------------------------- | ------------ |
| `import N = require('./n')`, `import * as N` or `import { N }`, `export = N`     | those of `N` |
| `enum N { A, B }` and `export = N`                                               | `A` `B`      |
| `class N { static s = 1 }` and `export = N`, or `export = class { … }`           | `s`          |
| `function N() {}`, `N.x = 1` and `export = N`                                    | `x`          |
| `export = A.B`, or `import B = A` and `export = B`                               | those of it  |
| `declare namespace N.M { … }` and `export = N`                                   | `M`          |
| `export import z = N.a` in the namespace                                         | `z`          |
| in `.js`: `const e = exports`, or `const e = module.exports = {}`, and `e.a = 1` | `a`          |
| in `.js`: `module['exports'].a = 1`                                              | `a`          |

Of the 10 declaration files, 9 name an import and one has `export import`.

## Root cause

By reading: the reader of [bug 1186](./fixed/1186-the-names-a-commonjs-module-exports-are-not-counted.md) has the members of a namespace alone (`assigned_members`, `native/crates/eess-ts-native/src/reader/exports.rs`), and in a JavaScript file only what is written on `exports` or `module.exports` itself
(`reader/commonjs.rs`). What a rule's own function gets from `getExportedDeclarations()` follows these forms in a TypeScript file already (`exported.rs`).

## Fix

Not built.

## Verification

- [ ] Red test written first, through the public door: the table above.

Deferred: none
