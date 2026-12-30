---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A finding can go quiet** (bug 1255): a package that a key of `paths` matches has a path now also where that key leads to no file. So `onlyImportFrom('**/node_modules/zod/**')` no longer reports an import of `zod`, and `should().extend('Component')` no longer reports a class that extends such a package's `PureComponent`.

**A check that was green can turn red**, for the same reason: `notImportFrom('**/node_modules/zod/**')`, and `should().notExist()` over the classes that `extend()` or `implement()` finds.

```jsonc
// tsconfig.json: types of your own, for packages that have none
{ "module": "nodenext", "paths": { "*": ["./types/*"] } }
```

With this, no import of an ES module led to a package, for eess looked in `types` alone. TypeScript goes on to `node_modules`, and so does eess.

**Who is affected:** projects under `"module": "node16"` or `"nodenext"` with a key of `paths` that takes a package's name, as `"*"` or `"zod"`, and those under `"moduleResolution": "classic"`. A key as `"@/*"` takes none. A rule that names the package, as `notImportFrom('zod')`, was right before.
