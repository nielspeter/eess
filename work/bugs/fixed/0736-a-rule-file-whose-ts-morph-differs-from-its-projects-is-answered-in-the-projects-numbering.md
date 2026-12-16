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
- **Whose constants.** The rule file's ts-morph, where the command line runs it (`check`, `baseline`,
  `doctor`, and while a file loads). It is kept on `globalThis`, as the kernel's registered texts are
  ([ADR-024](../../../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md)), because a
  package manager that keeps peers apart installs eess-ts once per ts-morph, and the rule file then
  imports another copy than the command line's. For a rule run any other way, the working directory's:
  nothing in the family reads a caller's frame, and this does not start.
- **A matcher's kinds** are numbered as the views of the call being answered are, and a hand-written
  matcher's are read by its rule's project's table; each is then compared as any kind is. Outside a
  rule they are the rule file's.
- **A project the caller built by hand** is read with the rule file's ts-morph (the working
  directory's outside the command line) only after its own program is checked: its `string` type's
  flags and its files' kind against that TypeScript's table. Where they differ every type read of it is
  refused, a named check too, since the checker's own tests would read the wrong bits. Its own nodes
  are found by their kind's name where they are numbered otherwise.

**A judgement in this.** Reading a hand-built project with the rule file's ts-morph rather than the
working directory's is not a guess between the two: it is checked against the program before it is used.
Without it, `eess-ts check packages/x/arch.rules.ts` from a root with another ts-morph would be refused
though the rule file, its project and its constants all agree.

**What is not seen**, and so is not claimed:

- Which ts-morph a rule outside the command line imports. A package's test run from a root whose
  ts-morph differs is refused for a value the two number otherwise, though its own imports agree with
  its project; the refusal says so, and to run it from the package's folder. The other way round, a
  script in a third folder, over a project that agrees with the working directory, is answered, and
  nothing is compared with that script's own ts-morph.
- A rule file another command line runs (`eess-mermaid check`) counts as outside eess-ts's.
- A constant the rule file takes from a module that imports a third ts-morph, or from `typescript`.
- ts-morph's own nodes, where eess-ts hands them out: `project()._project`, and a file the engine builds
  no view of ([bug 0740](../0740-the-nodes-of-a-ts-morph-project-eess-ts-made-answer-another-numbering.md)).
- Where neither the rule file nor the working directory resolves a ts-morph, nothing is compared: the
  rule file can import none.
- Two TypeScripts of one minor version are taken to number alike, as
  [bug 0734](./0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)
  does.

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
- [x] Red test: a project the caller built by hand.
      `it('is read by the ts-morph of the rule file, whatever ts-morph the working directory has')` and
      `it('is refused by name where the ts-morph that made it is not the one eess-ts would read it by')`:
      `notAcceptParameterOfType(isString())` passed over a string parameter, green.
- [x] What must not be refused, in the same file: one ts-morph; a rule file beside its project's, run
      elsewhere; `it('a value ts-morph 27 and 28 number alike')`;
      `it('a named check, and a rule that reads no numbered value')`.
- [x] Each new branch broken once and its test seen red: 41 rows, each kind-taking member, both probes of
      a hand-built project, each command, the shared rule-file state and its restore among them. Four
      were green at first and are pinned now: an unreadable second TypeScript behind a flag alone, one
      view read by two rule files, a flag the rule passes in
      (`packages/ts/tests/cli/type-flags-numbering.test.ts`), and one branch of `tsMorphAnchorOf` that
      a fallback made redundant, folded into the other.
- [x] Time, one ts-morph, 1.0.3 against this, alternating: `eess-ts check` of a rule that reads no
      number over this package's `src`, median of 15: 0.197 s and 0.196 s. Of a condition that reads
      every node's `getKind()` and every class property's `getFlags()` there, median of 20: 1.76 s and
      1.79 s (processor time 3.37 s and 3.37 s), inside the spread of the runs. No ts-morph and no
      second TypeScript is loaded where there is one ts-morph version
      (`packages/ts/tests/cli/ts-morph-unloaded.test.ts`, whose
      pattern now tells ts-morph's own files from a package npm nests under it).
- [x] eess-ts's suite, 3,690 of 3,690 on ts-morph 27 (2 min 42 s) and on 28 (1 min 50 s).
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none.
