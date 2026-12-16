---
'@nielspeter/eess-ts': patch
---

A rule that compares a number eess-ts answers with another ts-morph's constants is refused by name
instead of answered wrong (bug 0736). **A run that was green on 1.0.3 can now be refused**: it was green
because the rule compared two numberings.

- **What was wrong.** eess-ts writes every number it hands a custom condition or predicate (a node's
  `getKind()`, a type's `getFlags()`, a compiler option) in the numbering of the ts-morph the rule's
  project installed. A rule that imports another ts-morph compared it with that one's constants.
  ts-morph 27 and 28 number 64 of 71 `TypeFlags` differently, so `type.getFlags() & TypeFlags.Union`
  answered false for a union.
- **Who it affects.** Only a repository with more than one ts-morph version installed, counting one a
  tool brings. With one version nothing changes.
- **What you see now.** A value the two number differently is refused: the message names the enum, both
  ts-morphs with their version and folder, and what to do. A value they number alike (every node kind,
  in 27 and 28), a check by name and a rule that reads no number are not refused.
  - A rule file that `eess-ts check` runs is compared by the ts-morph that file resolves, and by each
    loaded one that no rule file of the run resolves: a condition, a preset or a tool it imports brought
    that one. **A right rule file that imports a tool with a ts-morph of its own can be refused**: compare
    by name, or check it in a run that does not import the tool.
  - A rule run by `.check()` is compared by every ts-morph its process has loaded. A package's own test
    is answered from any working directory. **A process that loads two ts-morphs whose numbers differ
    refuses both sides**, also a rule that was right: run each package's rules in a process of its own.
    Vitest's `forks` and `threads` pools do, unless `isolate` is off or a setup file imports the other
    ts-morph; its `vmThreads` and `vmForks` pools share loaded modules between test files.
- **Answered right now.** A matcher you wrote (`syntaxKinds`) and a project you built
  (`new Project(…)`) were read with the working directory's ts-morph, so
  `notAcceptParameterOfType(isString())` could pass over a string parameter. They are read with the
  rule's project's, and with the ts-morph that made the project.
- **What to do.** Install one ts-morph version (`npm ls ts-morph` shows them), or compare by name:
  `type.isUnion()`, `node.getKindName()`.
- **Still not seen, and can pass wrongly:** the nodes of `project()._project` or of a project you built,
  which are that ts-morph's own; a constant written into the rule's file as a number, or by a bundler; and
  a mask the two define over different bits (`ObjectFlags.ObjectTypeKindMask`). A matcher's `syntaxKinds`
  written as numbers are now read as the project's ts-morph numbers kinds, not the working directory's.
