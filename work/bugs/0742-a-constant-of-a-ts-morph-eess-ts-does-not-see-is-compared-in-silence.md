# Bug 0742: a constant of a ts-morph eess-ts does not see is compared in silence

## Status

- **State:** Draft — each case measured on 1.0.3 and on
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)'s branch;
  no red test.
- **Severity:** Low — a rule can pass wrongly with no refusal, but only in a repository with two ts-morph
  versions, and in none of the ordinary layouts: each case below also needs something unusual. The
  nearest to ordinary is the first.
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

- **An imported condition or preset whose ts-morph another rule file of the same run resolves.**
  `tools/preset` (27), used by a rule file of 28, in one run with `packages/y`'s rule file of 27: 27 is
  taken to be that file's. Run alone, the first file is refused.
- **An imported condition or preset whose ts-morph the config file loaded first.** What a config file
  loads is not counted, as it compares nothing itself.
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

**What is new against 1.0.3.** One of these: a matcher's kinds written as numbers (or inlined), of a
ts-morph of TypeScript 5.8 or older over a project of 5.9 or newer, or the other way round. 1.0.3 read
them by the working directory's table, and so found the nodes where that was the ts-morph the numbers
came from. They are now read by the project's. Kinds do not differ inside the peer range. The others
1.0.3 answered wrong too.

## Root cause

A number carries no mark of whose constants it is compared with. eess-ts compares with the ts-morphs it
has evidence of, and these layouts leave none, or leave it looking like another file's.

## Fix

Not decided. Each case is narrow and its own. Resolving the working directory's ts-morph without
`NODE_PATH` closes the last. Attributing a loaded ts-morph to the rule file whose load brought it would
see the first only where that file loads it first.

## Verification

- [ ] Red test written first for each case the fix claims.
- [ ] A run of two rule files whose ts-morphs differ, each beside its own project, still answers both.
- [ ] `npm run validate` green.

Deferred: none
