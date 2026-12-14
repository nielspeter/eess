---
'@nielspeter/eess-ts': patch
'@nielspeter/eess-binding': patch
---

A call about one node the caller holds (`getElementName`, `createViolation`, `cyclomaticComplexity`,
`linesOfCode`, `buildFingerprint`) no longer sends the node's whole file with it, and the engine no
longer parses and walks that file again on every call (bug 0703). The file's text crosses once per
engine handle and version of its text, and the engine keeps what it reads of it, bounded by weight;
a file edited or moved in memory is sent again, and a handle that let a file go asks for it again. A call
costs what its node does, flat in its file's size. Answers do not change. `extractCallbacks` still
sends its file with every call.
