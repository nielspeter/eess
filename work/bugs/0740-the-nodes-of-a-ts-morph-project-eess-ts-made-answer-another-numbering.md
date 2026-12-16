# Bug 0740: the nodes of a ts-morph project eess-ts made answer another numbering than the rule file's

## Status

- **State:** Draft — measured while fixing
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md);
  no red test.
- **Severity:** Medium — a wrong answer with no refusal, but only for a rule that asks for
  `project()._project` (`@internal`), or meets a file the engine builds no view of, in a repository with
  two ts-morph versions.
- **Origin:** self-found · [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
- **Reported:** 2026-12-16

## Symptom

[Bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
refuses a value eess-ts writes where the rule file's ts-morph numbers it otherwise than the project's.
It compares what the native view answers. Where eess-ts hands a rule ts-morph's own nodes instead, it
writes no number and compares none:

- once a rule file reads `project()._project`, the elements of its rules are that ts-morph project's
  own nodes, made by the ts-morph the project resolves;
- an element of a file the engine builds no view of is such a node too.

A rule file at a monorepo's root that imports another ts-morph then compares the two in silence.

## Reproduction

A root with ts-morph 27 and `packages/x` with ts-morph 28 (a real copy in its `node_modules`);
`root.rules.ts` reads `void p._project`, then
`c.getProperties()[0].getType().getFlags() & TypeFlags.Union` for `u: string | number`. Measured on
[bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)'s
branch: the type's flags are `134217728`, the imported `TypeFlags.Union` is `1048576`, and the rule says
`union=false`. Without the `_project` line the same rule is refused by name.

## Root cause

eess-ts chooses the ts-morph that makes the project (`tsMorphProject` in
`packages/ts/src/core/project.ts`), and the nodes it makes answer for themselves: no value passes
through eess-ts, so none can be compared when it crosses.

## Fix

Not decided. What crosses cannot be seen, so the choice is at the hand-out: refuse `_project`, and an
element of an unviewed file, where the two ts-morphs number any enum they share otherwise (which also
refuses a rule that reads no number); or make the project with the rule file's ts-morph where eess-ts
knows it, which numbers the nodes as the rule reads them but is then not the project's own ts-morph.

## Verification

- [ ] Red test written first: the reproduction above, refused or answered right.
- [ ] The same for an element of a file the engine builds no view of.
- [ ] `npm run validate` green.

Deferred: none
