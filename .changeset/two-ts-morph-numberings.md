---
'@nielspeter/eess-ts': patch
---

In a repository with two ts-morph versions, a custom rule could compare a number from one with a constant
of the other and pass wrongly. Such a value is now refused by name (bug 0736). **A check that was green
can turn red.** With one ts-morph version nothing changes; a tool can bring a second one (`npm ls ts-morph`
shows them).

- **What was wrong.** A node's `getKind()`, a type's `getFlags()` and a compiler option are answered in the
  numbers of the ts-morph the checked project installed. A rule that imports another version compares them
  with other numbers: 27 and 28 differ in 64 of 71 `TypeFlags`, so `type.getFlags() & TypeFlags.Union` was
  false for a union.
- **What is refused.** A value the two versions number differently. The message names both ts-morphs and
  their folders. `eess-ts check` looks at the ts-morph the rule file resolves, and at any other that an
  import of it brought. A rule run by `.check()` is compared with every ts-morph its process has loaded.
- **What to do.** Install one version, or compare by name: `type.isUnion()`, `node.getKindName()`.
  `instanceof` is refused in more of these layouts than a number is (bug 0748).
- **A right rule can be refused too**, where eess-ts cannot tell which ts-morph it compares with: a rule
  file that imports a tool with its own ts-morph, or a process that loads two. Run those rules apart.
  Vitest's `forks` and `threads` pools keep test files apart, unless `isolate` is off or a setup file imports
  the other ts-morph; `vmThreads` and `vmForks` do not.
- **Now answered right.** `new Project(…)` handed to a rule, and a matcher of your own (`syntaxKinds`), were
  read with the working directory's ts-morph; `notAcceptParameterOfType(isString())` could miss a string
  parameter. A project is read with the ts-morph that made it, a matcher with the checked project's.
- **What can still pass wrongly.** An imported condition, matcher or preset whose ts-morph another rule file of the
  same run, or the config file, also uses; the nodes of `project()._project` and of a `new Project(…)`,
  which answer their own ts-morph's numbers; a constant written into the rule as a number, or by a bundler;
  and a mask such as `ObjectFlags.ObjectTypeKindMask`.

The guide's "A repository with two ts-morph versions" has each case and its remedy.
