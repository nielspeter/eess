# Bug 1186: `haveMaxExports()` and `exportSymbolNamed()` see no name that a CommonJS module or an `export =` exports

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0; 0.16.0 answers otherwise. No red test is written.
- **Severity:** High. **A false green, in released code**, in eess-ts since 1.0.0: `haveMaxExports()` passes over every CommonJS JavaScript file, whatever it exports, and `exportSymbolNamed()` selects none.
- **Origin:** self-found · the measurement of [bug 1180](./fixed/1180-what-export-equals-or-module-exports-names-is-told-as-not-exported.md), 2026-12-29
- **Reported:** 2026-12-29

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

0.16.0 answers 0 too for the first CommonJS module any rule asks it about, and the number above for each one after it. [Migrating to 1.0](../../docs/migrating-to-1.0.md) says that a CommonJS module's exports are
"judged whatever rule asks first". That is true of `noUnusedExports()` alone.

In 3,000 CommonJS files of packages at hand, 1,739 count fewer names than in 0.16.0, and so do 68 of 6,251 installed declaration files, by an `export =`.

## Root cause

By reading: these rules ask for a file's `exports` (`exports_of`, `native/crates/eess-ts-native/src/rest.rs`). The CommonJS names stand in a table of their own (`Facts::commonjs`), and the members of what `export =`
names in another, which only `unused.rs` reads.

## Fix

Not built. Its changeset has to say that `haveMaxExports()` can turn red over CommonJS files.

## Verification

- [ ] Red test written first, through the public door: the table above.
- [ ] `haveConsistentExports()`, which reads the same names, is not measured.

Deferred: none
