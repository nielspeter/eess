---
'@nielspeter/eess-binding': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red** (bug 1281): `notImportFrom('**/node_modules/express/**')`, which our documentation taught, passed over `import express from 'express'`. The types of `express` are in `@types/express`, and that was the only folder the import was known by. A package with no types was found by no glob on a folder at all. And without the `**/`, `'node_modules/zod/**'` found no package that lies at the root of a repository or in pnpm's store. An import of an installed package is now found by its folder, `node_modules/<package>/…`, wherever the package manager put it:

```ts
// finds `from 'express'`, with its types in `@types/express` or with none
modules(p)
  .that()
  .resideInFolder('src/domain/**')
  .should()
  .notImportFrom('**/node_modules/express/**')
```

The same goes for `onlyHaveTypeImportsFrom()`, for a `!…` in `onlyImportFrom()`, and for `importFrom()` as a filter, which selects more modules, as `notImportFrom()` there selects fewer. In 33 configurations at hand, 29 of 382 such bans were blind to an import that the package's name finds, and 271 of those with no `**/`. Each finding names an import that the rule forbids. If one is meant to be there, exclude it.

**A finding of `onlyImportFrom()` can go quiet.** `onlyImportFrom('src/**', '**/node_modules/**')` reported an import of a package with no types, and of a package's stylesheet. It lets them in now. An import of a name that is not installed is still reported.

**A finding of `dependOn()` can go quiet.** `dependOn('**/node_modules/express/**')` reported a module that does import `express`.

Only a glob that names the folder `node_modules` is asked of this name, so no other rule changes. A ban on a package is best written by its name, `'express/**'`, and the documentation says so now: that finds an import of a package that is not installed too, and of one in your own workspace, which its folder in `node_modules` does not.

`doctor` called a ban by the folder of a workspace's own package "met by a package", and the ban finds nothing. It is a finding now, with what to write. For a package that is not installed `doctor` lists what to write, and exits as before.

A finding that was there is told in the same words, so a baseline keeps its entries. An older eess-ts gets the change to its rules by its kernel, `@nielspeter/eess`, which brings the engine.
