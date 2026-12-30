---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**Findings go quiet**: an import of what is no source file, `import './button.css'`, is judged by the path it leads to, `src/ui/button.css`. It was known by its letters alone, which no glob with a folder matches (bug 1189). These no longer report such an import, where the path is one the rule allows:

- `onlyImportFrom('src/**')`, and `notImportFrom('!src/**')`.
- `strictBoundaries()`, of a feature's own `./button.css`.
- `onlyImportFrom('./**')`. The `./` counts for nothing in a glob, and `**` is every path, so this rule reports no import at all now. It had only these. Write the folder: `'src/ui/**'`.
- `dependOn('**/*.css')`, which is met by it.

The same goes for `.vue`, `.svg`, a `.js` file that the project does not take in, an import with a query, and **an import that leads to no file at all**: `./legcay.js` leads into `src`, and that it is misspelt is for TypeScript to say (for an `import './legcay.js'` with no names only with `noUncheckedSideEffectImports`). To find yours: run your rules before and after you update, with `--format json`, and compare.

**A check that was green can turn red**:

- `notImportFrom('**/*.css')` finds `import './button.css'`. It found none, in every version of eess-ts.
- `strictBoundaries()` reports shared code that imports a feature's stylesheet.
- `notImportFrom('**/db/**')` reports an import that leads into `db` to a file that is not there, as after a folder is moved away.
- `notImportFrom('**/setup.ts')` finds the import of a file of your own that has no `import` and no `export`.
- `.that().importFrom('**/*.css')` selects the modules with such an import, and `onlyHaveTypeImportsFrom()` judges them.

`./button.css` still matches too. An import by an alias (`@/ui/button.css`) is known by its letters alone, as before. A baseline knows the findings it knew. The message of a finding by a `!` glob names the path now, so an `.excluding()` written for `"./button.css"` needs the path.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
