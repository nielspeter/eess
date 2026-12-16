---
'@nielspeter/eess-ts': patch
---

A rule whose file imports another ts-morph than the one its project installed is no longer answered
wrong in silence (bug 0736). **A run that was green on 1.0.3 can now be refused**: it was green because
the rule compared two numberings.

- **What was wrong.** eess-ts writes every number it hands a custom condition or predicate (a node's
  `getKind()`, a type's `getFlags()`, a compiler option) in the numbering of the ts-morph the rule's
  project installed, and the rule compares it with the constants of the ts-morph its own file imports.
  ts-morph 27 and 28 number 64 of 71 `TypeFlags` differently, so `type.getFlags() & TypeFlags.Union`
  answered false for a union.
- **Who it affects.** Only a repository with more than one ts-morph version installed:
  - a rule file at a monorepo's root over a package with its own ts-morph;
  - `eess-ts check packages/x/arch.rules.ts` run from a root with another ts-morph, where a matcher you
    wrote (`syntaxKinds`) or a project you built (`new Project(…)`) was read with the root's:
    `notAcceptParameterOfType(isString())` passed over a string parameter;
  - the same rules run by `.check()` in a script or a test.

  With one ts-morph version nothing changes.

- **What you see now.** A value the two number differently is refused by name: the enum, both ts-morphs
  with their version and folder, and the fix. A value they number alike (every node kind, in 27 and 28),
  a named check such as `type.isUnion()`, and a rule that reads no number are not refused. The two
  cases in the middle are answered right where the rule file installs its own ts-morph.
- **What to do.** Install one ts-morph version (`npm ls ts-morph` shows them), or compare by name:
  `type.isUnion()`, `node.getKindName()`. Or keep a package's rule file in that package.
- **Rules you run with `.check()`.** eess-ts cannot see which file the rule is in, and compares the
  working directory's ts-morph. A package's test run from a root with another ts-morph is therefore
  refused where it reads such a value, though its own imports agree with its project: run it from the
  package's folder.
