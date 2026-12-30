---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A finding can go quiet**: `beImported()` no longer says "is not imported by any other module" of a file that has no `import` and no `export`, where a module imports it, such as a `setup.ts` behind `import '../db/setup.js'` (bug 1190). The finding was wrong. To find yours: look among your findings of `beImported()`, or in your baseline, for such a file.

**A check that was green can turn red**: where `src/ui/u.ts` has `import '../db/setup.js'`, for what `setup.ts` does, `respectLayerOrder()`, `notDependOn()` and `beFreeOfCycles()` of slices, `onlyBeImportedVia()` and the preset `layeredArchitecture()` see that import.

TypeScript does not call such a file a module, and the rules that go from file to file passed over an import of it, in every version of eess-ts. They answer now as they do when the file holds an `export {}`.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
