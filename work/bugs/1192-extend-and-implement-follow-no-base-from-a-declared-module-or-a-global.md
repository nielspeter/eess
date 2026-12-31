# Bug 1192: `extend()` and `implement()` follow no base from a `declare module 'x'` or a global

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0 and after the fix of
  [bug 1191](./fixed/1191-extend-and-implement-follow-no-base-behind-an-export-equals.md); 0.16.0 answers otherwise. No red test is written.
- **Severity:** Medium. A false green, in released code, in eess-ts since 1.0.0. The base that a class writes is matched by its text, so what is missed is what stands above it, or a base under another name. Node's own modules are declared so.
- **Origin:** self-found · the fix of [bug 1191](./fixed/1191-extend-and-implement-follow-no-base-behind-an-export-equals.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

With `@types/node`, and `classes(p).that().extend(name).should().notExist()`:

| the class                                                              | the name       | 0.16.0 | now      |
| ---------------------------------------------------------------------- | -------------- | ------ | -------- |
| `import { Transform } from 'node:stream'`, `class A extends Transform` | `Transform`    | found  | found    |
| the same                                                               | `Duplex`       | found  | **none** |
| the same                                                               | `Stream`       | found  | **none** |
| `import EE from 'node:events'`, `class C extends EE`                   | `EventEmitter` | found  | **none** |

The same holds of a base in a `declare module 'x' { … }` of the project, in a `declare global`, in a script (a file with no import and no export), in a global namespace (`NodeJS.EventEmitter`), and of `React.Component` by the global that
`export as namespace React` makes. A name that an addition (`declare module './b' { … }`) puts in a module is one more.

Other forms that 0.16.0 follows and eess-ts since 1.0.0 does not, found by the second review of [bug 1191](./fixed/1191-extend-and-implement-follow-no-base-behind-an-export-equals.md). In each the base stands in a file of the project, and
only what the clause does not write is missed: `extends n['Base']`, `(n.Base as typeof n.Base)`, and a `const X` that is a conditional, an `as`, an array pattern or a destructured name with a default; and
a class whose base is a parameter, `(X: typeof Base) => class extends X`. And where one block of a namespace `N` exports a class `Base` and a later one an interface `Base`, `implements N.Base` misses what the interface extends. Low, each: they are rare, and none needs the design below. (A member of an object is [bug 1197](./1197-extend-and-implement-follow-no-base-behind-an-object-or-a-commonjs-export.md).)

In 424 installed declaration files, 34 of 5,154 pairs of a class and a name it reaches are missed, all by this.

## Root cause

The walk goes from a file to a file (`native/crates/eess-ts-native/src/rest/followed.rs`). `node:events` leads to no file, and a name that no file declares or imports has no symbol. No table says which file declares a module or a global, and
which files the `types` of a project bring.

## Fix

Not designed. It needs the modules and the globals that the whole program declares, with the files that `types` and `/// <reference types>` bring, read once for a run. `noUnusedExports()` builds part of that
(`program_of`, `native/crates/eess-ts-native/src/unused.rs`). What it costs in time and memory is to be measured with `@types/node` before it is chosen.

## Verification

- [ ] Red test written first, through the public door: the table above.

Deferred: none
