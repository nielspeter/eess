---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A stylesheet, a text or an image imported with a query is judged no longer** (bug 1168). `import css from './a.css?raw'`, as Vite has it, made `a.css` a source file of the project, so a rule over `modules()` named it, or searched it for calls. `import './a.css'` never did. An import with a query (`?raw`, `?url`, `?worker`), or with a `#`, now leads where the same import leads without it: `./a.css?raw` to no file, `./w?worker` to `w.ts`, as before. An accepted finding on such a file can leave your baseline.

**A check that was green can turn red**, in two places:

- **`notImportFrom('./w?worker')` finds the import.** From 1.0.0 to 1.2.0 a relative import with a query was known by its file's path alone. It is found by both now, by `notImportFrom('**/w.ts')` as before. The same for the other rules on what a module imports.
- **Under `moduleResolution` `node16` and `nodenext`, a file that is only imported with a query is judged.** `await import('./w.js?v=1')`, by which Node loads a module afresh, led to no file, so `w.ts` was passed over unless `files`, `include` or another import held it, and a rule on the path did not find the import.

The engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.

eess-ts 0.16.0 followed no import with a query. A layer that may not import `./db/w` may not import `./db/w?worker`, so this one does.
