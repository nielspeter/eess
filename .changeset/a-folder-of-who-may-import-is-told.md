---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: `onlyBeImportedVia('!src/old')` let every importer in, those in `src/old` too, and said nothing (bug 1224). The globs are asked of the path of each file that imports, and no file has the path of a folder. Such a rule now fails, as `notImportFrom('src/old')` does:

```
A glob of this rule's importer condition names a folder, and an importer is a file: "!src/old" matches the folder
"src/old", which exists, and no file, so it lets every importer in. To name what is in it, write "!src/old/**".
```

It is told of `'!src/old/'`, `'!old'` and `'!**/old'` too, where the folder exists, and beside any other glob. No baseline or comment takes the finding away. Write the glob that it gives. If the rule then finds importers, they were there before, and the rule did not see them.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
