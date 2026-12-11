---
'@nielspeter/eess-ts': patch
---

eess-ts loads ts-morph, and the TypeScript it carries, on its first use rather than when it is
imported, and a project's `getSourceFiles()` asks the native engine for its files' views when the
caller first reads more of a file than its path (findings 6149, 6150). A run whose rules the engine
judges whole no longer spends some 150 ms loading ts-morph, and a rule file that lists its
project's files by path no longer builds a view of each. Nothing a rule reports changes: each file
of the list is its `SourceFile` as before, the same object its nodes' `getSourceFile()` hands.
