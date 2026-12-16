# Bug 0742: a constant of a ts-morph eess-ts does not see is compared in silence

## Status

- **State:** Draft — measured on the two reviews of
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md) and its
  second round; no red test.
- **Severity:** Medium — a rule can pass wrongly with no refusal, inside the peer range, but only in a
  repository with two ts-morph versions and in the layouts below. None is new: 1.0.3 answered each the
  same.
- **Origin:** self-found · the enforcement review of
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
- **Reported:** 2026-12-16

## Symptom

[bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
refuses a value a rule would compare with another numbering's constants, where eess-ts sees that
numbering: the rule file's ts-morph under its command line, every loaded ts-morph for a rule run by
`.check()`. These are not seen. In each, `getFlags() & TypeFlags.Union` says false for a union, or the
comparison is otherwise wrong, and the rule passes.

Under the command line:

- **A condition, preset or constant imported from a package that has its own ts-morph.** `tools/preset`
  (27) exports a condition; the root rule file, the root and the project are 28. `eess-ts check` exits 0.
  The same rule run by `.check()` is refused, since 27 is loaded.
- **A root rule file that re-exports a package's rules** is judged by the root's ts-morph: a root of 28
  over rules written against 27 passes, and a root of 27 over a package that agrees with its own project
  is refused although the rule is right.

However the rule is run:

- **Constants a bundler wrote into the rule's file** (a bundle, or Vitest's dependency optimizer with
  ts-morph in it): no ts-morph is loaded for them, and nothing shows them.
- **A mask.** `ObjectFlags.ObjectTypeKindMask` is `1343` in TypeScript 5.9 and `142607679` in 6.0. Every
  bit of a type's object flags is named alike in both, so the value crosses, and
  `(flags & ObjectFlags.ObjectTypeKindMask) === ObjectFlags.Anonymous` is true with 27's mask and false
  with 28's, for an instantiation expression's type (`8388624`) in a project of 28.

By `.check()` only, and narrow:

- **A ts-morph eess-ts itself loaded first** (`project()._project`) is not counted as the rule's, so that
  a rule that never imports it is not refused. A rule that imports it only afterwards
  (`await import('ts-morph')`) is then not compared with it.
- **A ts-morph loaded inside a condition**, after that same call back has already read a number: the
  cache is read once a call back.

## Root cause

A number carries no mark of whose constants it is compared with. eess-ts compares with the ts-morphs it
has evidence of, and these layouts leave none.

## Fix

Not decided. For the command line, comparing with the loaded ts-morphs as well as the file's would see
an imported preset, but one run loads several rule files, each with its own ts-morph, and would then
refuse every file after the second version is loaded. Counting only what a file's own load adds misses a
ts-morph an earlier file had loaded. Neither was built. A mask could be refused by name if the caller's
mask crossed, and it does not: the comparison is in the caller's code.

## Verification

- [ ] Red test written first for each layout above that the fix claims.
- [ ] A run of two rule files whose ts-morphs differ, each beside its own project, still answers both.
- [ ] `npm run validate` green.

Deferred: none
