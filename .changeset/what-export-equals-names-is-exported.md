---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**Findings that a declaration is not exported can go quiet** (bug 1180): `export =` and CommonJS export what they name, and eess-ts did not take them so.

```js
class Store {}
function open() {}
module.exports = { Store, open } // exports both
```

The same holds of `module.exports = Store`, of `exports.open = open`, and of `export = Store` in a `.ts` or `.d.ts` file. A finding of `areNotExported()` or `beExported()` on such a declaration goes.

**A check that was green can turn red**:

- Rules with `areExported()` over `functions()`, `classes()` and `types()` select such declarations now. They passed over a JavaScript file that exports by `module.exports` or `exports.x` alone. A rule of your own that asks a function for `isExported()` gets `true` for them.
- A rule with `areNotExported()` whose every subject was such a declaration has nothing left to judge, and says so ("examined 0 subjects").
- `haveMaxExports()` and `exportSymbolNamed()` see every name that a `declare module './b.js'` adds to a module, where an `export * from './b.js'` hands it on. If one of the names had an `export` before it, those without were left out (bug 1183).

Not taken for exported, as in eess-ts 0.16: `module.exports = { Store, size: 1 }` and `{ Other: Store }`, where not every property is a name alone, and `exports.open = function open() {}`. And `haveMaxExports()` and `exportSymbolNamed()` still see no name that a CommonJS file exports (bug 1186).

Who is affected: a project whose rules judge JavaScript files (`allowJs`) that export by CommonJS, or that has an `export =`. In eess-ts since 1.0.0; the engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.
