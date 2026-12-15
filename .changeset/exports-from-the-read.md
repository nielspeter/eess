---
'@nielspeter/eess-ts': patch
'@nielspeter/eess-binding': patch
---

`getExportedDeclarations()` answers a file's exports from the read its view came from (bug 0727): on
1.0.1 an export renamed in place was answered by its new name with its old declaration (`q`, whose
node read `b = 2`).
