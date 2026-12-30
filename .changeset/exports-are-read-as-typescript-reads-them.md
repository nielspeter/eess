---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A finding can go quiet** (bug 1252): an import has a path now where the first condition of a package's `exports` names no file, or JavaScript without types. TypeScript goes on to the next condition there, and so does eess. A class that extends such a package's `PureComponent` is seen to extend `Component`, so `should().extend('Component')` reports it no longer. Nor does `onlyImportFrom('**/node_modules/svgo/**')` report an import of `svgo`.

**A check that was green can turn red**, for the same reason: `notImportFrom('**/node_modules/svgo/**')`, and `should().notExist()` over the classes that `extend()` or `implement()` finds.

Two forms of `exports` are common:

```jsonc
// svgo, yargs, class-variance-authority, cytoscape: an ES module had no path
{ "import": "./dist/index.mjs", "types": "./dist/index.d.ts" }
// @modelcontextprotocol/sdk: `…/sdk/types.js` had no path from any file
{ "./*": { "types": "./dist/esm/*.d.ts", "import": "./dist/esm/*" } }
```

**Who is affected:** projects under `"module": "node16"` or `"nodenext"`, and fewer under `"moduleResolution": "bundler"`. Of 8,792 names that 1,457 packages export, 46 had no path from an ES module, 12 from a CommonJS file and 12 under `bundler`. A rule that names the package, as `notImportFrom('svgo')`, was right before.
