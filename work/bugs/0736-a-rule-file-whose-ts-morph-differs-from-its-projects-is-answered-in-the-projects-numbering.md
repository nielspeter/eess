# Bug 0736: a rule file whose ts-morph differs from its project's is answered in the project's numbering

## Status

- **State:** Draft — measured by the enforcement review of
  [bug 0734](./fixed/0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md);
  no red test.
- **Severity:** High — a wrong answer with no refusal, which
  [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s clause 6
  ("refused by name, never dropped or guessed") rules out.
- **Origin:** self-found · the enforcement and architecture reviews of
  [bug 0734](./fixed/0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)
- **Reported:** 2026-12-15

## Symptom

[Bug 0734](./fixed/0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)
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

eess-ts resolves the adopter's ts-morph from the project (the design of [bug 0734](./fixed/0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)) or the working directory;
it never asks which ts-morph the rule file imports, and where the two can differ it chooses one in
silence.

## Fix

Not built; a decision first. Either anchor at the rule file (the command line knows it; a programmatic
caller does not), or refuse by name when the ts-morph the working directory (or the rule file)
resolves numbers the crossed enum otherwise than the project's, with the remedy "align the ts-morph
versions, or use a named check". The matcher's kinds follow the same anchor as the call's project. A
construction-time tripwire on a checker over a program it did not build (compare
`checker.getStringType().flags` with its TypeScript's `TypeFlags.String`) would turn the hand-built
case into a refusal whatever the anchor.

## Verification

- [ ] Red test written first: the review's monorepo, rule file at the root, refused or answered right.
- [ ] Red test: a matcher's kinds and the view's kinds from one table in that layout.
- [ ] `npm run validate` green.

Deferred: none
