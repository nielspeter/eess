# Bug 0734: a type's flags are numbered by the checker's TypeScript, not the adopter's ts-morph

## Status

- **State:** Fixed — 2026-12-15, on `fix/0725-eess-ts-without-ts-morph`: every enum value that crosses
  the view is written in the numbering of the adopter's ts-morph, or refused by name with a remedy,
  as the owner decided on the design reviews of that day; ts-morph 28 is admitted to the peer range.
- **Severity:** High — a condition comparing a type's flags with ts-morph's `TypeFlags` could answer
  wrong with no error, and so pass over what it exists to catch.
- **Origin:** self-found · the adopter review of
  [bug 0732](./0732-eess-ts-installs-ts-morph-for-its-types.md); a regression of
  [bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md)'s fix, on the
  same branch, before it shipped
- **Reported:** 2026-12-15 · **Fixed:** 2026-12-15

## Symptom

Every number the view hands out or takes in, not only a type's flags. Since
[bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md) the checker is the
project's own `typescript`, and `Type.getFlags()` answered that TypeScript's numbers. An adopter's
condition compares them with the `TypeFlags` it imports from its ts-morph (`type.getFlags() &
TypeFlags.Union`), whose numbers are those of the TypeScript ts-morph carries. Where the two number an
enum otherwise, the comparison was silently wrong. 1.0.2 answered in ts-morph's numbering, because its
checker was ts-morph's TypeScript.

## Reproduction

- Red through the built command line, on the branch before the fix:
  `packages/ts/tests/cli/type-flags-numbering.test.ts` (committed red first, 884a4587),
  `it('a union is a union by the TypeFlags of a ts-morph whose TypeScript numbers them otherwise')`
  answered `u union=false` for `u: string | number`.
- Measured with real packages, on the branch before the fix: a project on TypeScript 6.0.2 with
  ts-morph 27, and a project on TypeScript 5.9.3 with ts-morph 28.0.0, a condition reading
  `getFlags() & TypeFlags.Union` with `TypeFlags` from ts-morph: both answered `union=false` for a union.

**The survey.** Every enum of TypeScript 5.9.3 against 6.0.2 (ts-morph 28's), name by name:

| enum                                                                                                                           | values renumbered                      | names only in 6.0          |
| ------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------- | -------------------------- |
| `TypeFlags`                                                                                                                    | 64 of 71                               | `Reserved3`                |
| `ObjectFlags`                                                                                                                  | 1 of 44 (`ObjectTypeKindMask`, a mask) | none                       |
| `NodeFlags`                                                                                                                    | 0 of 41                                | `Unreachable`              |
| `ScriptTarget`                                                                                                                 | 0 of 15                                | `ES2025`, `LatestStandard` |
| `NodeResolutionFeatures`, `ContextFlags`, `ContainerFlags` (internal, never handed out)                                        | 3, 0, 0                                | 1 each                     |
| `SyntaxKind`, `SymbolFlags`, `TypeFormatFlags`, `ModifierFlags`, `ModuleKind`, `ModuleResolutionKind`, `JsxEmit`, `ScriptKind` | 0                                      | none                       |

Aliased single bits in 5.9 (two or three names on one bit), which 6.0 moves together: `TypeFlags` 7,
`ObjectFlags` 6, `SymbolFlags` 1. Across minors kinds move too (the architecture review measured
`SyntaxKind` 207 of 394 renumbered between 5.6.3 and 5.9.3), which the view's kind numbering already
handled by name.

The view's enum-valued members, read from ts-morph 27's declarations
(`tests/core/numbered-members.test.ts` lists them): `Node.getKind` and every node member that takes a
kind (the view's kind table), `CommentRange.getKind`, `Type.getFlags`, `Type.getObjectFlags`,
`Type.getText`'s format flags, `Symbol.getFlags`, `Symbol.hasFlags` and the project's
`getCompilerOptions`. Every other ts-morph member typed with an enum (`getCombinedModifierFlags`,
`getLanguageVersion`, `getScriptKind`, `getLanguageVariant`, a type checker's, a program's) is refused by
name by the view, which does not answer it.

## Root cause

The view is ts-morph-shaped ([ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
clause 6), and clause 6 promised the adopter's numbering for `getKind()` alone.
[Bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md) moved the
checker to the project's TypeScript and left every other number the checker writes in that
TypeScript's numbering.

## Fix

The design, decided by the owner on an architecture and a product review of 2026-12-15, as one rule at
the view's boundary: the project's own TypeScript decides what a type is; the adopter's ts-morph
decides how every enum value the view hands out or takes in is written. [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) is amended (its Status
and clause 6) and gated by two Enforcement rows.

- **One resolver** (`packages/ts/src/native-typescript.ts`). The adopter's ts-morph is resolved from the
  rule's project (its tsconfig, a workspace's first), not the working directory: a monorepo's package
  with its own ts-morph is numbered by it. The working directory anchors only reads that name no
  project (a project built by hand, a matcher). Kinds, flags, options and comment kinds read from it.
  Where the ts-morph carries the producer's major and minor version (its `@ts-morph/common`'s manifest,
  read without loading anything), nothing is translated and its TypeScript is not loaded; the premise,
  stated in the code, is that TypeScript renumbers an enum only in a minor or major release.
- **Kinds** are the adopter's ts-morph's numbering; with no ts-morph, the project's `typescript`'s own
  `SyntaxKind`, read from any package that has one (a `typescript` without the checker's API still
  numbers its kinds); eess-ts's own only where the project resolves none; refused by name where the
  project's has no `SyntaxKind` (the audit's E1: never another TypeScript's numbers in silence).
- **Flags** (`TypeFlags`, `ObjectFlags`, `SymbolFlags` out; `TypeFormatFlags`, `SymbolFlags` in) are
  rewritten bit by bit through the bit's names. Refused by name: a bit with no name in the source; a bit
  none of whose names the target has as one bit; names that alias one bit in one TypeScript and
  different bits in the other; two source bits landing on one target bit; the sign bit (6.0's
  `Reserved3`), which counts as unnamed.
- **Compiler options** TypeScript numbers (`target`, `module`, `moduleResolution`, `jsx`, …) are
  rewritten by the value's name in TypeScript's option table; a value with no counterpart (a TypeScript
  6 project's `target: es2025` with ts-morph 27) refuses only the read of that option, not the others.
- **A limit, kept:** the ts-morph is the rule's project's. A rule file at a monorepo's root over a
  package whose own ts-morph differs from the root's is numbered by the package's, which its project
  resolves, not the one the rule file imports.
- **Refusals carry a remedy**: compare by name with the view's named checks (`type.isUnion()`, …), or
  install a ts-morph of the project's TypeScript. `docs/custom-rules.md` says so.
- **ts-morph 28 is admitted** (`^27.0.2 || ^28.0.0`): measured below. CI keeps 27, the version the
  devDependency and lockfile pin, in its `test` job, and runs eess-ts's suite on 28 in a new
  `ts-morph-28` job (`.github/workflows/ci.yml`), which installs 28 without touching the lockfile and
  checks it got 28.
- Three tests that pinned the installed ts-morph's version now pin what they mean, so the suite runs on
  28 too: the shape file names the lockfile's ts-morph and equals the installed one's shape (27's and
  28's are equal, measured); the strict-family tripwire reads eess-ts's own `typescript`
  ([bug 0733](../0733-the-strict-family-tripwire-reads-the-typescript-ts-morph-carries.md)'s first
  half); the hoisted-install test expects the carried TypeScript to load where its minor differs from
  the project's, and ts-morph and `minimatch` never.

## Verification

- [x] Red first, through the built command line: `packages/ts/tests/cli/type-flags-numbering.test.ts`
      (committed red, 884a4587), with a stand-in ts-morph whose TypeScript numbers `TypeFlags` as
      6.0.2 does and `ObjectFlags`, `SymbolFlags`, `TypeFormatFlags` with mirrored bits:
      `it('a union is a union by the TypeFlags of a ts-morph whose TypeScript numbers them otherwise')`
      (flags out and in, object flags, symbol flags, format flags);
      `it('a ts-morph of the same TypeScript version answers unchanged, its TypeScript never loaded')`;
      `it('a flag with no counterpart in the numbering of the adopter ts-morph is refused by name')`;
      `it('aliases that one TypeScript puts on one bit and the other on two are refused by name')`;
      `it("the adopter's ts-morph is the project's, not the working directory's")`.
- [x] The audit's E1: `packages/ts/tests/cli/checker-typescript.test.ts`,
      `it("a rule that reads only nodes runs where the project's typescript cannot be read")`, its
      fixture's `SyntaxKind` now shifted by 1000, asserts `getKind()` is the project's number.
- [x] The inventory gate: `packages/ts/tests/core/numbered-members.test.ts`,
      `it('the view answers exactly the routed enum-typed members of ts-morph')`.
- [x] Each guard broken by hand once and seen red: translation out off (4 tests red), translation in
      off, the same-version path off (the TypeScript loaded), a missing counterpart dropped, the alias
      guard off, the checker anchored at the working directory, kinds read from eess-ts's own
      TypeScript (E1), and an unrouted `getCombinedModifierFlags()` on the view (the gate).
- [x] Real packages with the fix: TypeScript 6.0.2 with ts-morph 27, and TypeScript 5.9.3 with ts-morph
      28.0.0, answer `union=true`, `property=true`, `class=true`, `target=true` and the format flag
      right; a TypeScript 6 project's `target: es2025` with ts-morph 27 is refused by name.
- [x] ts-morph 28, before admitting it: this repository's suite with 28 installed, 3,621 of 3,621, and
      its `tsc` 0 errors; the first adopter, `tsc` over its 65 files that import eess 0 errors in 2.5 s
      (1.0.2: 0, 2.5 s), its 958 architecture tests on 28, all passing (3 min 39 s); the second adopter, after
      `npm update ts-morph`, 0 errors, `eess-ts check` the same output apart from the time, and
      `npm audit` 4 moderate → 0.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none.
