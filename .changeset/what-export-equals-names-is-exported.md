---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**Findings about what a file exports can go quiet** (bugs 1180 and 1186): `export =` and CommonJS export what they name, and eess-ts did not take them so.

```js
class Store {}
function open() {}
module.exports = { Store, open } // exports both
```

The same holds of `module.exports = Store`, of `exports.open = open`, and of `export = Store` in a `.ts` or `.d.ts` file. A finding of `areNotExported()` or `beExported()` on such a declaration goes. So does one of `haveDefaultExport()` on a file with an `exports.default = …`.

`noUnusedExports()` no longer reports two names nothing exports: the members of a namespace that an `export =` names, in a file with an `export *` of it, and those an ambient namespace leaves out of its `export { … }`.

**A check that was green can turn red**:

- Rules with `areExported()` over `functions()`, `classes()` and `types()` select such declarations now. They passed over a JavaScript file that exports by `module.exports` or `exports.x` alone. A rule of your own that asks a function for `isExported()` gets `true` for them.
- A rule with `areNotExported()` whose every subject was such a declaration has nothing left to judge, and says so ("examined 0 subjects").
- `haveMaxExports()` counts the names a CommonJS file exports (`exports.open = open`, `module.exports = { Store, open }`, a `static` of the class the module is), its JSDoc types, and the members of the namespace an `export =` names. It counted none of them. `exportSymbolNamed()` selects such a file, and `notHaveDefaultExport()` reports an `exports.default = …` (bug 1186).
- `haveMaxExports()` and `exportSymbolNamed()` also see every name that a `declare module './b.js'` adds to a module, where an `export * from './b.js'` hands it on. If one of the names had an `export` before it, those without were left out (bug 1183).

`areExported()` selects nothing for `module.exports = { Store, size: 1 }` or `{ Other: Store }`, where not every property is a name alone, nor for `exports.open = function open() {}`, as in eess-ts 0.16. `haveMaxExports()` counts the last and not the first two.

Who is affected: a project whose rules judge JavaScript files (`allowJs`) that export by CommonJS, or that has an `export =`. One that judges vendored or compiled JavaScript can get many findings at once: leave those files out with `.excluding(…)` or a predicate on the folder, or write the baseline again. In eess-ts since 1.0.0; the engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.
