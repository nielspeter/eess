---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A finding can go quiet** (bug 1254): a class that extends one of a package now extends what stands above it too, where that comes from a second package that exports for `import` alone. `should().extend('Component')` reported such a class and does so no longer.

**A check that was green can turn red**, for the same reason: `should().notExist()` over the classes that `extend()` or `implement()` finds, and over the types that `extendType()` finds. And under `node16` or `nodenext` with a `baseUrl`, `notImportFrom('src/shared')` is told that it can catch nothing, for an ES module cannot import a folder by its name. Write `'src/shared/**'`.

eess asked for the imports that a package's own files write as those of a CommonJS file. It asks now as TypeScript does, by the `type` and the extension of that file.

**Who is affected:** few. The projects are under `"module": "node16"` or `"nodenext"`, or have a package under `bundler` whose files are CommonJS. Of 9,931 imports in the ES modules of 3,029 installed packages, 21 led to no file, and none of these changes a rule that we know of.
