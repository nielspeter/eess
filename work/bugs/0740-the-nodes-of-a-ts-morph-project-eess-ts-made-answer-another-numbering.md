# Bug 0740: the nodes of a ts-morph project eess-ts made answer another numbering than the rule file's

## Status

- **State:** Draft — measured while fixing
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md);
  no red test.
- **Severity:** Medium — a wrong answer with no refusal, but only for a rule that asks for
  `project()._project` (`@internal`), is over a project another ts-morph built by hand, or meets a file
  the engine builds no view of, in a repository with two ts-morph versions (for a class, also with two
  installs of one version).
- **Origin:** self-found · [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
- **Reported:** 2026-12-16

## Symptom

[Bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
refuses a value eess-ts writes where the rule file's ts-morph numbers it otherwise than the project's.
It compares what the native view answers. Where eess-ts hands a rule ts-morph's own nodes instead, it
writes no number and compares none:

- once a rule file reads `project()._project`, the elements of its rules are that ts-morph project's
  own nodes, made by the ts-morph the project resolves;
- an element of a file the engine builds no view of is such a node too;
- the elements of a project the caller built by hand (`new Project(…)`) are the caller's own nodes. A
  helper that builds it with one ts-morph, for a rule that imports another, is this case.

A rule that imports another ts-morph than the one that made the nodes then compares the two in silence.
A named type check of eess-ts over such a project is right, as it is read with the ts-morph that made
it; only the numbers the nodes themselves answer are not compared.

**A class is the same question**, and there two installs of one version are enough, since each has classes of
its own. Found by the enforcement review of
[bug 0748](./fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md): a rule at the root over a package that
installs ts-morph itself, 28 beside the root's 27 or a second 27. One file of the package holds
`function outer() { namespace N { "use strict"; y } }`, which the engine builds no view of. `c instanceof ClassDeclaration`
is true for a class in any other file and false for one in that file, in one run, by `eess-ts check` and by `.check()`. With one ts-morph both are
true.

## Reproduction

A root with ts-morph 27 and `packages/x` with ts-morph 28 (a real copy in its `node_modules`);
`root.rules.ts` reads `void p._project`, then
`c.getProperties()[0].getType().getFlags() & TypeFlags.Union` for `u: string | number`. Measured on
[bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)'s
branch: the type's flags are `134217728`, the imported `TypeFlags.Union` is `1048576`, and the rule says
`union=false`. Without the `_project` line the same rule is refused by name.

The hand-built case: a helper at the root builds the project of `packages/y` with 27, and
`packages/y/y.rules.ts` imports 28 and reads the same flag. `eess-ts check` and `.check()` both say
`false`. A kind does the same between 24 and 28 (enforcement review of
[bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)).

## Root cause

A ts-morph project's nodes answer for themselves, whether eess-ts made it (`tsMorphProject` in
`packages/ts/src/core/project.ts`) or the caller did: no value passes
through eess-ts, so none can be compared when it crosses.

## Fix

Not decided. What crosses cannot be seen, so the choice is at the hand-out: refuse `_project`, and an
element of an unviewed file, where the two ts-morphs number any enum they share otherwise (which also
refuses a rule that reads no number); or make the project with the rule file's ts-morph where eess-ts
knows it, which numbers the nodes as the rule reads them but is then not the project's own ts-morph.

## Verification

- [ ] Red test written first: the reproduction above, refused or answered right.
- [ ] The same for a project the caller built by hand, and for an element of a file the engine builds no
      view of.
- [ ] The same for `instanceof`, with two installs of one version.
- [ ] `npm run validate` green.

Deferred: none
