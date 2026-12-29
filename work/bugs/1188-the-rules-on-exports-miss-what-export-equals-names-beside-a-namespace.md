# Bug 1188: the rules on exports miss what an `export =` names beside a namespace, and `exports` under another name

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0; 0.16.0 answers otherwise. No red test is written.
- **Severity:** Low, lowered from Medium when it was measured in the sources that rules judge. A false green, in released code, in eess-ts since 1.0.0, in forms that no project at hand writes: of 16,060 distinct sources of their own (8,693 TypeScript, 7,367 JavaScript) not one has an `export =`, nor another name for `exports`. Packages do: of the 6,318 files with CommonJS exports installed in this repository, ten count another number than in 0.16.0, all but one a smaller, and the reviewer of [bug 1186](./fixed/1186-the-names-a-commonjs-module-exports-are-not-counted.md) found 5 in 700 of its own choice. So did 10 of 6,251 declaration files.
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
| in `.js`: `const e = exports`, or `const e = module.exports = {}`, and `e.a = 1` | `a`          |
| in `.js`: `module['exports'].a = 1`                                              | `a`          |
| in `.js`: `this.b = 1` at the top, beside an `exports.a`                         | `b`          |
| in `.js`: `var lib = {}`, `lib.a = 1`, `module.exports = lib` inside a function  | `a`          |
| in `.js`: `const c = { rgb: {} }`, `module.exports = c`, `c.rgb.hsl = 1`         | `rgb`        |

The last three are the reviewer's. They were not looked for in the 16,060 sources.

Of the 10 declaration files, 9 name an import. The tenth has an `export import z = N.a` in the namespace. That form, and the `M` of `declare namespace N.M`, stood in this table until the fix of
[bug 1191](./fixed/1191-extend-and-implement-follow-no-base-behind-an-export-equals.md).

One file goes the other way: a bundle of `js-yaml` 3 counts 27 names here and none in 0.16.0. Why is not looked into; four small files with a call as the value of `module.exports` agree.

## Root cause

By reading: the reader of [bug 1186](./fixed/1186-the-names-a-commonjs-module-exports-are-not-counted.md) has the members of a namespace alone (`assigned_members`, `native/crates/eess-ts-native/src/reader/exports.rs`), and in a JavaScript file only what is written on `exports` or `module.exports` itself
(`reader/commonjs.rs`). What a rule's own function gets from `getExportedDeclarations()` follows these forms in a TypeScript file already (`exported.rs`).

## Fix

Not built, and left so until a project has one: it needs a design. What was found on the way, 2026-12-29, with 30 such forms asked of 0.16.0 and of this tree:

- Most of the real files write `import N = require('./n')` and `export = N`. The names are then another file's, so the facts of a file cannot hold them: each of the three rules has to follow the import, as it follows an `export *`.
- `noUnusedExports()` also needs a declaration to look the uses of each name up by. An enum's members and a TypeScript class's statics have none today; those of a CommonJS class have one (`CommonJsForm::Static`).
- `exported.rs` follows most of these forms for `getExportedDeclarations()` and declines the rest by name. It is the reader to build on, and it reads a file again.
- 0.16.0 gives the finding of an imported name the line it has in the other file. An `export *` is told at its own line here, and this should be too.

## Verification

- [ ] Red test written first, through the public door: the table above.

Deferred: none
