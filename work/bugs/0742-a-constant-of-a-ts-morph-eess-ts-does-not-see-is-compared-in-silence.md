# Bug 0742: a constant of a ts-morph eess-ts does not see is compared in silence

## Status

- **State:** Draft — each case measured on 1.0.3 and on
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)'s branch;
  no red test.
- **Severity:** Medium — a rule can pass wrongly with no refusal. It takes a repository with two ts-morph
  versions, but the first case below is inside the peer range and natural to write: a shared condition,
  and one run over every rule file.
- **Origin:** self-found · the reviews of
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
- **Reported:** 2026-12-16

## Symptom

[bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
refuses a value a rule would compare with another numbering's constants, where eess-ts sees that
numbering: under its command line the rule file's ts-morph, and each loaded one that no rule file of the
run resolves; for a rule run by `.check()`, every loaded one. These are not seen. In each, a comparison
such as `getFlags() & TypeFlags.Union` is wrong and the rule can pass.

Under the command line:

- **An imported condition or preset whose ts-morph another rule file of the same run resolves.** The root
  has 27 and `packages/b` 28; `shared/` at the root exports a condition that reads a type flag, and
  `packages/b`'s rule file uses it. One run over the root's rule file and `packages/b`'s exits 0 over a
  union: 27 is taken to be the root file's. `packages/b`'s file run alone is refused.
- **The same, where the config file imports that ts-morph.** What a config file loads is not counted, as
  it compares nothing itself. Running the rule file alone does not help here.
- **A `.check()` a rule file defers** (`setTimeout`) that runs while the next rule file loads is judged as
  that file's.

However the rule is run:

- **Constants written into the rule's own file**, by a bundler or by hand (`syntaxKinds: [213]`): no
  ts-morph is loaded for them. Vitest's dependency optimizer (`deps.optimizer.ssr`, off by default)
  does it where it is told to include ts-morph: it bundles the root's, so with 27 at the root a rule
  over a project of 28 is wrong, also a package's own rule that installs 28.
- **A mask.** `ObjectFlags.ObjectTypeKindMask` is `1343` in TypeScript 5.9 and `142607679` in 6.0. Every
  bit of a type's object flags is named alike in both, so the value crosses, and
  `(flags & ObjectFlags.ObjectTypeKindMask) === ObjectFlags.Anonymous` is true with 27's mask and false
  with 28's, for an instantiation expression's type (`8388624`) in a project of 28.
- **A ts-morph taken out of `require.cache`** before the rule runs.
- **A ts-morph loaded late**: inside a condition, after that call back has read a number, or between two
  reads outside any rule in one synchronous run. The cache is read again at each call back, at each
  rule's plan, and after each turn of the event loop.
- **A ts-morph eess-ts itself loaded first** (`project()._project`) and the rule imports only afterwards.
- **`NODE_PATH`, for a project that resolves no ts-morph.** Its answers are numbered by the working
  directory's ([bug 0734](./fixed/0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)),
  and `require`, unlike `import`, also looks in `NODE_PATH`, which pnpm's command shims set to its store.
  A ts-morph no package declares can then number them. For an application on TypeScript 6.0 with
  `NODE_PATH` naming a 27, a rule that compares with `typescript`'s own `TypeFlags` is wrong in silence,
  and right without `NODE_PATH`; one that compares with ts-morph 28's is refused though it is right.

- **Constants taken from `typescript`**, the one case that needs no second ts-morph: with ts-morph 28 on a
  TypeScript 5.9 project, `TypeFlags` imported from `typescript` says `false` for a union. The guide says
  to compare with ts-morph's. It is not refused, as most processes load `typescript` for other reasons.

**What is new against 1.0.3.** 1.0.3 finds the violation in these, and this version passes over it:

- a hand-written matcher shared from a root of ts-morph 24 over `packages/b` of 28 (or the reverse), run
  by `eess-ts check` together with a root rule file, in either order, or with a config file that imports
  ts-morph. `packages/b`'s file run alone is refused;
- a matcher whose `syntaxKinds` are written as numbers, or inlined, from the working directory's ts-morph
  where the project's numbers kinds otherwise.

That release read a matcher's kinds by the working directory's table, which was the matcher's own there;
they are now read by the project's. Kinds differ only between a ts-morph of TypeScript 5.8 or older (26
and before) and one of 5.9 or newer, so one of the two is outside the peer range (`^27.0.2 || ^28.0.0`).
Every other case here was answered wrong by 1.0.3 too.

**A class is the same question** since
[bug 0748](./fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md): `node instanceof ClassDeclaration` is false in
silence in each case above, except the mask and the constants of `typescript`, which are numbers only. Measured for a class:

- an imported condition whose ts-morph another rule file of the run resolves;
- a ts-morph bundled whole into the rule's file;
- a condition that asks with the ts-morph it imports, then loads another with `require()` and asks with that;
- a condition that asks while no ts-morph is loaded, then loads one that neither the project, the rule file nor the working
  directory resolves. The next call back is answered right, and so is a ts-morph one of the three resolves;
- a ts-morph eess-ts loaded for `project()._project` and the rule imports afterwards, where the caller holds another;
- a ts-morph taken out of `require.cache` and loaded again, where the rule holds the first. Taken out and not loaded again, it is
  refused: the `@ts-morph/common` it leaves shows it.

`error instanceof InvalidOperationError`, for what `asKindOrThrow()` and its siblings throw, is false wherever two copies are
loaded, also where eess-ts sees both. A condition that reports only such an error then passes. Refusing it would fail a rule that only catches the error, so
it is not refused.

## Root cause

A number carries no mark of whose constants it is compared with. eess-ts compares with the ts-morphs it
has evidence of, and these layouts leave none, or leave it looking like another file's.

## Fix

Not decided. For the matcher, comparing a hand-written matcher's kinds with every loaded ts-morph, also
those other rule files resolve, was prototyped: it refuses the runs with a root rule file, not the one
with a config file, and then also refuses two right rule files of 24 and 28 that each bring a matcher.
Resolving the working directory's ts-morph without `NODE_PATH` closes that case. Attributing a loaded
ts-morph to the rule file whose load brought it would see the first case only where that file loads it
first.

## Verification

- [ ] Red test written first for each case the fix claims.
- [ ] A run of two rule files whose ts-morphs differ, each beside its own project, still answers both.
- [ ] `npm run validate` green.

Deferred: none
