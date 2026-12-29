---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**An import of a file with no `import` and no `export` counts as a dependency** (bug 1190). TypeScript does not call such a file a module, and the rules that go from file to file passed over an import of it, in every version of eess-ts. They answer now as they do when the file holds an `export {}`.

**A check that was green can turn red**: where `src/ui/u.ts` has `import '../db/setup.js'`, for what `setup.ts` does, `respectLayerOrder()`, `notDependOn()` and `beFreeOfCycles()` of slices, `onlyBeImportedVia()` and the preset `layeredArchitecture()` see that import.

**A finding can go quiet**: `beImported()` no longer says of `setup.ts` that no other module imports it.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
