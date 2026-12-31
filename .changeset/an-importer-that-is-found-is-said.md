---
'@nielspeter/eess-binding': patch
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
---

`onlyBeImportedVia('src/**', '!src/old/*')` was told that it can find no importer over a project in which it finds one, a file whose name holds a line break (bug 1226). It says which file that is now. For any other name nothing changes.
