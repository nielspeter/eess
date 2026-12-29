---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A stylesheet, an image or a missing file that a module imports has a path now, so findings can come and go** (bug 1189). `import './button.css'` was known by those letters alone, which no glob with a folder or a leading `**/` matches. It leads to `src/ui/button.css`, and every rule on what a module imports reads that. `./button.css` still matches too.

**A check that was green can turn red**:

- `notImportFrom('**/*.css')` finds `import './button.css'`. It found none, in every version of eess-ts. So for `.vue`, `.svg`, a `.js` file the project does not take in, an import with a query (`./button.css?raw`), and an import of a file that is gone.
- It also finds, by its path, the import of a file of your own that has no `import` and no `export`: `import './setup.js'` leads to `src/setup.ts`.
- `.that().importFrom('**/*.css')` selects the modules with such an import, and `onlyHaveTypeImportsFrom()` judges them.

**A finding can go quiet**: `onlyImportFrom('src/**')` no longer reports `import './button.css'` in `src/ui`, nor does `notImportFrom('!src/**')`, and `dependOn('**/*.css')` is met by it.

A baseline knows the findings it knew. In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
