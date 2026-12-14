---
'@nielspeter/eess-mermaid': patch
'@nielspeter/eess-binding': patch
---

eess-mermaid's reads of a parsed diagram (`parseDirectives`, `validateReferences`, `collectClasses`,
`collectRelationships`, `collectEntities`, `collectErRelationships`) ask the engine once per diagram,
at the first read, and answer every later read from what it kept (bug 0708): about 1 to 4 µs a read
where each parsed the diagram again (47 to 72 µs). A parse costs what it did. Answers do not change, and
each read hands back its own copy.
