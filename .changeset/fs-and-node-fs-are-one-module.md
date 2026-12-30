---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A finding of `onlyImportFrom()` can go quiet** (bug 1240): `fs` and `node:fs` are one module now, whichever name a file writes and whichever the rule has. `onlyImportFrom('node:*')` reported `import 'fs'`, and `onlyImportFrom('fs')` reported `import 'node:fs'`. Both were wrong. The same goes for a requirement by `dependOn('fs')`, and for a glob with `!`, as `notImportFrom('!node:*')`.

**A check that was green can turn red.** `notImportFrom('fs')` passed over a file that writes `node:fs`, and `notImportFrom('node:fs')` over one that writes `fs`. Each finds both now. So do `onlyHaveTypeImportsFrom()`, `restrictedPackages` of `layeredArchitecture()`, and `importFrom()` as a filter, which selects more modules, as `notImportFrom()` there selects fewer. In 108 configurations at hand, a ban on `fs` found 26 imports of 815.

```ts
// finds `from 'fs'` and `from 'node:fs'`
modules(p).that().resideInFolder('src/domain/**').should().notImportFrom('fs')
```

A name is still a glob, and says nothing of what is below it: write `'fs/**'` to have `fs/promises` too. `node:test`, `node:sqlite` and `node:sea` have one name: `'test'` is a package. So has a name that an alias leads to a file of your project, and one of a package that the nearest `package.json` asks for: npm's `buffer`, for a browser, is no module of Node's.

A finding names the import as the file writes it, so a baseline keeps its entries. If a rule lists both names, it can stay as it is.
