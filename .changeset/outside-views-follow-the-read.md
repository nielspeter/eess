---
'@nielspeter/eess-ts': patch
---

`p.getSourceFiles()` outside a rule hands each file as the engine reads the project now (bug 0722):
after a file was edited, a second list named the new files but handed the edited file's old text and
statements on 1.0.1. A file object a caller kept from an older list is refused by name when it is read
further ("the project changed on the disk since getSourceFiles() listed it: list its files again").
