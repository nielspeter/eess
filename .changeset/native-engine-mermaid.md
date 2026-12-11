---
'@nielspeter/eess-mermaid': major
---

**Breaking (@nielspeter/eess-mermaid):** diagrams are parsed and judged by eess's native engine,
which `@nielspeter/eess` loads from `@nielspeter/eess-binding`; the langium grammar is
deleted, and `langium` is no longer a dependency. Verdicts, findings and reports are the same as
before.

- The parser API hands back plain objects: `parseClassDiagram`, `parseErDiagram`, `collectClasses`,
  `collectRelationships`, `collectEntities`, `collectErRelationships`, `parseDirectives`,
  `validateReferences` and a diagram's `ast` give every member you read of langium's nodes (`$type`,
  names, members, relationships, a reference's `$refText`), in langium's order. Langium's own
  members are gone: `$container`, `$containerProperty`, `$containerIndex`, `$cstNode` (and with it a
  node's position), `$document`, and a reference's `ref`.
- On a platform the release ships no library for, every rule fails with
  `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found and the
  platforms the release ships.
- How often, and in what order, a `satisfy()` function is called is not promised: it is asked step
  by step. A pure function sees no difference.
