# Bug 0736: a rule file whose ts-morph differs from its project's is answered in the project's numbering

## Status

- **State:** Fixed — 2026-12-16, on `fix/0736-ts-morph-numbering`: a value the two ts-morphs number
  otherwise is refused by name, and one they number alike crosses.
- **Severity:** High — a wrong answer with no refusal, which
  [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s clause 6
  ("refused by name, never dropped or guessed") rules out.
- **Origin:** self-found · the enforcement and architecture reviews of
  [bug 0734](./0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)
- **Reported:** 2026-12-15 · **Fixed:** 2026-12-16

## Symptom

[Bug 0734](./0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)
writes every enum value the view crosses in the numbering of the ts-morph the rule's project resolves
(its tsconfig), the working directory's where the project resolves none. Three layouts use another anchor, or the rule's constants come from another ts-morph,
and nothing refuses:

- **A rule file at a monorepo's root over a package** whose own ts-morph carries another TypeScript
  minor: the rule imports the root's `TypeFlags`, and the answer is in the package's numbering. The
  review measured `f … isUnion=true flagUnion=false`, the same exit status, nothing said.
- **A hand-written matcher's kinds**: `kindNameOf()` (`packages/ts/src/native-view.ts`) and
  `ExpressionMatcher.syntaxKinds` (`packages/ts/src/core/recorded.ts`, handed out by
  `packages/ts/src/helpers/matchers.ts`) number kinds by the working directory's ts-morph, while the
  view numbers a node's kind by its project's. `matcher.syntaxKinds.includes(node.getKind())` mixes two
  tables. 27 and 28 number `SyntaxKind` alike, so it does not show there; 5.6 and 5.9 differ in 207 of
  394 kinds.
- **A project the caller built by hand**: the checker over it (`Checker.held`,
  `packages/ts/src/native-checker.ts`) reads with the working directory's ts-morph's TypeScript, where
  the caller's project was made by whatever ts-morph its rule file imports.

## Reproduction

The review's probe: a monorepo whose root's ts-morph carries TypeScript 5.9 and whose `packages/x`
has a ts-morph of TypeScript 6.0; `root.rules.ts` at the root checks `project('packages/x/tsconfig.json')`
reading `f.getReturnType().getFlags() & TypeFlags.Union` for a union. It answers false.

## Root cause

eess-ts resolves the adopter's ts-morph from the project (the design of [bug 0734](./0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)) or the working directory;
it never asks which ts-morph the rule file imports, and where the two can differ it chooses one in
silence.

## Measured

Every enum the view writes, compared name by name between the TypeScripts real ts-morphs carry. The
record's three are ts-morph 24 (TypeScript 5.6.2), 27 (5.9.2) and 28 (6.0.2); 23, 25 and 26 were read
too.

| enum                                                          | 24 against 27 (5.6, 5.9)                            | 27 against 28 (5.9, 6.0)                            |
| ------------------------------------------------------------- | --------------------------------------------------- | --------------------------------------------------- |
| `SyntaxKind`                                                  | 207 of 394 renumbered, 2 new (every kind above 165) | alike                                               |
| `TypeFlags`                                                   | alike                                               | 64 of 71 renumbered, 1 new (`Any`, `Unknown` alike) |
| `ObjectFlags`                                                 | alike                                               | 1 of 44: `ObjectTypeKindMask`, a mask, no one bit   |
| `SymbolFlags`, `TypeFormatFlags`                              | alike                                               | alike                                               |
| the options' numbers (`target`, `module`, …, by option table) | none renumbered; new `es2024`, `node18`, `node20`   | none renumbered; new `es2025`                       |

- Inside the peer range (27 and 28) only a type flag, and `target: es2025`, can cross wrong. Kinds
  differ only against a ts-morph of TypeScript 5.8 or older.
- A type flag's number changed in 6.0 alone, and a kind's in 5.9 alone (5.7 moved four kinds no parsed
  file holds). So two numbers of a program tell every one of these TypeScripts apart where it matters:
  the flags of its `string` type (4 or 32) and the kind of its files (307 or 308).

## Fix

The decision: refuse by name; do not choose between two ts-morphs. An ordinary project has one, and is
not touched.

- **What is compared** (`packages/ts/src/native-numberings.ts`): the value that crosses, in the two
  numberings, not the versions. A flags value is refused where it holds a bit the two name otherwise; a
  kind (answered, or passed in to `isKind()`, `getDescendantsOfKind()` and the rest) where they give
  the number other names; a compiler option when it is read, where its number is another value or none.
  `type.getFlags()` of an `any` crosses between 27 and 28, of a union does not. The refusal is the
  view's own (`EessViewError`, so a caught one still declines the rule), and names the value in both
  enums, both ts-morphs by version and folder, and the remedy.
- **Whose constants** (`packages/ts/src/native-readers.ts`).
  - Where the command line runs the rule file (`check`, `baseline`, `doctor`, and while a file loads),
    that file's ts-morph, and each loaded one that no rule file of the run resolves: an import brought
    that one, a shared condition, a preset or a tool. The run's files are named before the first is
    loaded, so two right rule files with different ts-morphs are answered in either order. What the
    config file or eess-ts itself loads is not counted. Both facts are kept on `globalThis`, versioned, as
    the kernel's registered texts are
    ([ADR-024](../../../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md)), because a
    package manager that keeps peers apart installs eess-ts once per ts-morph, and the rule file then
    imports another copy than the command line's.
  - For a rule run any other way, every ts-morph this thread has loaded, read from Node's module cache
    and told by its package. A rule can only compare with the constants of a ts-morph that was loaded, so
    where all of them number a value as the answer does, no comparison can be wrong. One that only
    eess-ts loaded (for `_project`) is not counted. With none loaded nothing is compared.
- **A matcher's kinds** are numbered as the views of the call being answered are, and a hand-written
  matcher's are read by its rule's project's table; each is then compared as any kind is.
- **A project the caller built by hand** is read with the loaded ts-morph whose `Project` it is. Where
  that one cannot be found (a test runner that empties the cache), the program's own numbers are checked
  first, its `string` type's flags and its files' kind, and where they differ from the TypeScript it
  would be read with, each read of eess-ts's is refused. What its own nodes answer is
  [bug 0740](../0740-the-nodes-of-a-ts-morph-project-eess-ts-made-answer-another-numbering.md).

**The first round compared the working directory's ts-morph** for a rule run by `.check()`. The two
reviews measured it wrong both ways: a package's own test run from the root was refused though its
ts-morph and its project's agreed, also where only a tool had brought the other one; and a rule in a
folder with a third ts-morph was answered in silence. A spike then ran 41 layouts in plain Node and 19 under Vitest, on 1.0.3,
the first round and this, and this alone in 6 real npm and pnpm installs. Every correct rule is answered
and every wrong one refused, with two exceptions: what
[bug 0742](../0742-a-constant-of-a-ts-morph-eess-ts-does-not-see-is-compared-in-silence.md) keeps, and
one deliberate refusal, that a process which loads two ts-morphs whose numbers differ (Vitest with
`isolate` off, with a setup file that imports one, or in its `vmThreads` and `vmForks` pools) refuses both
sides, because it cannot tell which the rule compares with. The call site
(`util.getCallSites()`) was weighed and not used: it names the file that reads a number, not the one
whose constants it is compared with.

**The imported ts-morph was added last**, on the re-check. Without it this branch added a silent pass of
its own: a matcher shared from a root with ts-morph 24, over a package of 28, which 1.0.3 read by the
working directory's table and found, was read by the project's and passed. Its cost is a refusal of a
right rule file that imports a tool with another ts-morph, and of the run's other files judged after it,
for a value the two number otherwise. Both remedies the message names work: compare by name, or check
the rules in a run that does not import the tool.

The matcher case is refused where `packages/b`'s rule file is run alone, and still passes in silence beside
a root rule file or a config file that imports ts-morph. 1.0.3 found it there. It takes a ts-morph outside
the peer range, and [bug 0742](../0742-a-constant-of-a-ts-morph-eess-ts-does-not-see-is-compared-in-silence.md) states it.

**What it rests on.** Node documents `require.cache` for `require` only, and says of `import` that it
"is not used"; in fact a CommonJS module that `import` loads is there. Each way a rule is commonly run is
pinned in both directions by `packages/ts/tests/cli/ts-morph-loaded.test.ts`: Node with an ES module,
CommonJS, TypeScript and a dynamic `import()`; jiti; a worker thread; and Vitest's `forks`, `threads`
and `vmThreads`, and with ts-morph inlined. Measured once and not pinned: tsx, Jest's ES modules, a load
hook that returns its own source, Bun 1.4, and npm's and pnpm's real layouts.

**What is not seen**, and so is not claimed, is in
[bug 0742](../0742-a-constant-of-a-ts-morph-eess-ts-does-not-see-is-compared-in-silence.md). The nearest
to hand is a shared condition whose ts-morph another rule file of the run resolves. A constant of
`typescript` itself is not ts-morph's, and the guide says to compare with ts-morph's. Two TypeScripts of
one minor version are taken to number alike, as
[bug 0734](./0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)
does. [Bug 0743](../0743-a-types-compilertype-answers-undefined-for-its-flags.md) and
[bug 0745](../0745-two-copies-of-eess-ts-in-one-process-lose-a-files-view.md) were found beside
this and are their own.

## Verification

- [x] Red test written first: the review's monorepo, rule file at the root, refused or answered right.
      `packages/ts/tests/cli/ts-morph-numberings.test.ts`, committed red (67543901) over the source of
      1.0.3: 11 of 16 red, each for its wrong answer. It drives the built command line and a script that
      calls `.check()`, over real ts-morphs 24, 27 and 28 (devDependencies under an alias):
      `it('a type flag read by a rule file at the root is refused by name')` and
      `it('a type flag read by a script that calls check() at the root is refused by name')` said `false`
      for a union; `it('a kind read, searched or passed by a rule file at the root is refused by name')`;
      `it('a compiler option the ts-morph of the rule file has no number for is refused alone')`.
- [x] Red test: a matcher's kinds and the view's kinds from one table in that layout.
      `it('a hand-written matcher finds its nodes whatever ts-morph the working directory has')` was green
      over a property assignment it forbids;
      `it('a hand-written matcher of kinds its project numbers otherwise is refused by name')` likewise;
      `it('the kinds a matcher of eess-ts names are the kinds the nodes answer')` found 0 of 2 calls.
- [x] Red test: a project the caller built by hand:
      `it('is read by the ts-morph that made it, whoever runs the rule and whatever file made it')`.
      `notAcceptParameterOfType(isString())` passed over a string parameter, green.
- [x] Red test: a rule run by `.check()`, `packages/ts/tests/cli/ts-morph-loaded.test.ts`, over the first
      round's build: 22 of 47 red in it and in `ts-morph-numberings.test.ts`.
      `it('a flag, run from the root')` was refused;
      `it('in a folder of its own, and at the root where the package is the working directory')` said `false` for a
      union in silence.
- [x] eess-ts's own matcher's kinds, which no test held:
      `it('the kinds a matcher of eess-ts names are refused against the constants of another ts-morph')`.
- [x] What must not be refused, in the same file: one ts-morph; a rule file beside its project's, run
      elsewhere; `it('a value ts-morph 27 and 28 number alike')`;
      `it('a named check, and a rule that reads no numbered value')`.
- [x] Red test: a ts-morph an import brings into a run of the command line:
      `it('a matcher another folder exports, with the kinds of its own ts-morph, is refused')` passed over
      a call, and `it('a condition, a preset and the rules of a package with its own ts-morph are refused')`
      said `false` for a union.
- [x] Each branch broken once, as it was built, and its test seen red: 69 rows, 66 in the built output
      and 3 in the source. Ten were green first and are pinned now, six of them because the loaded
      ts-morphs alone answered every test of the rule file, until those tests ran a file of the other
      ts-morph before it.
- [x] Time, one ts-morph, 1.0.3 against this, alternating: `eess-ts check` of a rule that reads no number
      over this package's `src`, 0.207 s and 0.204 s (median of 15). Of a condition that reads every
      node's `getKind()` and every class property's `getFlags()`, the medians came out 2% to 12%
      slower on a loaded machine, and the fastest of 22 runs 1.393 s and 1.418 s. Counted inside
      that run, what this adds is about 5 ms: 207,464 asks at 16 ns, and two reads of the module cache.
      One read costs 10 µs at 25 modules (a Vitest process here holds 29) and 0.5 ms at 3,000. No ts-morph
      is loaded where it was not before (`packages/ts/tests/cli/ts-morph-unloaded.test.ts`, whose pattern
      now tells ts-morph's own files from a package npm nests under it).
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.
- [ ] A constant of a ts-morph that nothing shows, and ts-morph's own nodes: deferred→[bug 0742](../0742-a-constant-of-a-ts-morph-eess-ts-does-not-see-is-compared-in-silence.md),
      and [bug 0740](../0740-the-nodes-of-a-ts-morph-project-eess-ts-made-answer-another-numbering.md).

Deferred: [bug 0742](../0742-a-constant-of-a-ts-morph-eess-ts-does-not-see-is-compared-in-silence.md),
[bug 0740](../0740-the-nodes-of-a-ts-morph-project-eess-ts-made-answer-another-numbering.md).
