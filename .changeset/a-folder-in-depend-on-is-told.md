---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: any import met `dependOn('!src/log')`, one of a file in `src/log` too, and the rule said nothing (bug 1282). An import leads to a file, and no file has the path of a folder. A selection by `.that().notImportFrom('!src/log')` left out each module that imports anything for the same reason. Both fail now, as `onlyImportFrom('!src/log')` does:

```
A glob of this rule's import condition names a folder, and an import leads to a file: "!src/log" matches the folder
"src/log", which exists, and no file, so any import meets it. To name what is in it, write "!src/log/**".
```

A scope alone, `'!@acme'`, is told in the same way. No baseline or comment takes the finding away. Write the glob that it gives. What the rule finds then was there before, and the rule did not see it.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
