---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: `notImportFrom('./legacy*')` passed over every `import './legacy-api.js'`, and said nothing (bug 1181). An import is matched by the path it leads to, `src/ui/legacy-api.ts`, and a glob that starts with `./` or `../` matches no such path. A rule that passes for that reason alone fails now, and says what to write:

```
A glob of this rule's import condition passes over the import it is written for: src/ui/page.ts:3 imports
"./legacy-api.js", which leads to "src/ui/legacy-api.ts", and "./legacy*" is matched against that path and
not against the text (4 imports are passed over so). To name "src/ui/legacy-api.ts", write "**/legacy*", or
"src/ui/legacy*" for that folder alone
```

It is one finding for each such glob, and no baseline or comment takes it away. The same goes for `importFrom()` in `.that()`, `onlyHaveTypeImportsFrom()`, and a `'!./legacy*'` in `onlyImportFrom()` or `dependOn()`.

What such a glob matches is as it was. Nothing is said where the rule's answer does not hang on it: where another glob of the rule answers for the import, or the glob finds the import by its text (`'./button.css'`). A finding of `onlyImportFrom('./legacy*')` or `dependOn('./legacy*')`, which reports such an import already, says in its `Fix:` line what to write.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
