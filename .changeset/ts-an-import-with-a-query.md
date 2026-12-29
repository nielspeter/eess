---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A stylesheet, a text or an image imported with a query is judged no longer** (bug 1168). `import css from './a.css?raw'`, as Vite has it, made `a.css` a source file of the project, so a rule over `modules()` named it, or searched it for calls. `import './a.css'` never did. An import with a query (`?raw`, `?url`, `?worker`), or with a `#`, now leads where the same import leads without it: `./a.css?raw` to no file, `./w?worker` to `w.ts`, as before. An accepted finding on such a file can leave your baseline.

`onlyImportFrom('./w?worker')` allows that import now, where it reported it: the import is known by its text too.

**A check that was green can turn red**, in three places:

- **`notImportFrom('./w?worker')` finds the import.** From 1.0.0 to 1.2.0 a relative import with a `?` or a `#` in it was known by its file's path alone. It is found by both now, by `notImportFrom('**/w.ts')` as before. The same for the other rules on what a module imports.
- **Under `moduleResolution` `node16`, `nodenext` and `classic`, a file that is only imported with a query is judged.** `await import('./w.js?v=1')`, by which Node loads a module afresh, led to no file, so `w.ts` was passed over unless `files`, `include` or another import held it, and a rule on the path did not find the import.
- **A rule on types is refused where the project has such a file.** TypeScript follows no import with a query, so its program does not hold `w.ts`, and `haveReturnTypeMatching()` over it ends in "the file is not in the program". Under `bundler` and `node10` it was so already; under the three above it is new, where the rule judged the other files and said nothing of `w.ts`. Name the file in the `files` or `include` of your tsconfig. The refusal says so now.

**A known limit.** A mark in what a name leads to, and not in the import, leads to no file any more, as in TypeScript: `"imports": { "#w": "./src/w.ts?x" }` in `package.json`, or a target in `paths` such as `./src/w?worker` under `node10`. Write the target without the mark.

The engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.

eess-ts 0.16.0 followed no import with a query. A layer that may not import `./db/w` may not import `./db/w?worker`, so this one does.
