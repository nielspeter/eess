# Bug 0732: eess-ts installs ts-morph for its types

## Status

- **State:** Fixed — 2026-12-15, on `fix/0725-eess-ts-without-ts-morph`: ts-morph is a regular peer
  dependency of eess-ts (`^27.0.2`), on the owner's decision of 2026-12-15, and no dependency; a
  patch (1.0.3), which the owner accepted knowing a package manager that does not install peers
  (Yarn, npm's `legacy-peer-deps`) then leaves it out.
- **Severity:** Medium — every adopter installs ts-morph, and with it the `npm audit` advisories that
  [bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md) took off every
  path eess-ts runs but not out of the install.
- **Origin:** self-found · the types half of
  [bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md), split out on
  its reviews (a bug closes with its PR and cannot defer to itself)
- **Reported:** 2026-12-15 · **Fixed:** 2026-12-15

## Symptom

`packages/ts/package.json` keeps `ts-morph ^27.0.2` in `dependencies`, because 62 of eess-ts's source
files import ts-morph's types, and its declarations hand them to adopters. An adopter's `npm audit`
reports the advisories of `ts-morph` → `@ts-morph/common` → `minimatch` (4 moderate on the second
adopter measured; 3 moderate and 1 high on this repository's lockfile), though eess-ts no longer
loads ts-morph to judge, view or check.

## Reproduction

The measurements are [bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md)'s,
section "The types half, measured": the 1.0.2 release against two builds on throwaway worktrees of
the two adopters, `tsc` over every file of theirs that imports an eess package (single runs, on a
shared machine).

- **A, eess-ts's own view types** (ts-morph's declarations generated into eess-ts without its
  `#private` brands): 64 errors in 14 files of the first adopter even with ts-morph installed,
  its typecheck 2.8 s → 12 min 25 s; eess-ts's own tests no longer typecheck (4 errors).
- **B, ts-morph an optional peer for its types**: the first adopter, which imports ts-morph in 20
  places without declaring it, fails with 53 errors until it adds `ts-morph` to its devDependencies,
  then 0 errors, 2.8 s; the second adopter: 0 errors, its `eess-ts check` the same output apart from
  the time (a configuration finding in both, 0 rules judged), `npm audit` 4 moderate → 0. Not run:
  the first adopter's test suite (a value import of `Node` or `SyntaxKind` would fail at run time
  too).

## Root cause

[ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 10
keeps ts-morph a dependency of eess-ts "for that runtime only", and eess-ts's public types are
ts-morph's. Any removal changes what an adopter installs, and so needs that clause amended.

## Fix

The owner decided (2026-12-15): ts-morph's types are part of eess-ts's public API (the nodes an
adopter's own predicates and conditions receive), so ts-morph is a **peer dependency** the adopter
shares, installed by default (npm 7+), not optional, with the range `^27.0.2 || ^28.0.0` only if
eess-ts's types fit ts-morph 28, else `^27.0.2`. They do not fit: the range is `^27.0.2` (below). Then no adopter edits anything, the adopter
chooses the version (a fresh install picks 28, whose tree has no `minimatch` advisory), and no
adopter gets `any` for node types it never installed (option B's hidden cost, measured: with
`skipLibCheck` on and no ts-morph, eess-ts's node types read as `any`). Options A (eess-ts's own
types) and B (an optional peer) were built, measured and set aside (Reproduction).

- `packages/ts/package.json`: `ts-morph` leaves `dependencies`; `peerDependencies` holds
  `^27.0.2`, with no `peerDependenciesMeta` entry; eess-ts's own tests pin `^27.0.2` as a
  devDependency, and CI installs 27.0.2 from the lockfile, the range's only major.
- [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) is amended (Status; clause 10: "ts-morph is a peer dependency of eess-ts … for the types its
  public API shares with the adopter's own code; eess-ts never loads it at run time"; its
  Enforcement row), and so is [ADR-002](../../../adr/002-ts-morph-ast-engine.md)'s status line.
- The view's kind numbers keep following the adopter's ts-morph where one resolves, read without
  loading ts-morph, as [bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md) built (the amended ADR's clause 6, unchanged): with ts-morph 28, whose
  TypeScript (6.0) is not the project's (5.9), eess-ts loads `@ts-morph/common`'s own
  `typescript.js` for its kind table, never ts-morph itself or `minimatch`.
- The changesets say what an adopter sees; `docs/custom-rules.md` and CLAUDE.md's Dependencies row
  say what ts-morph is to eess-ts.

**ts-morph 28, measured, and not admitted.** Its types fit, and everything below passed, but the
adopter review then compared the two TypeScripts' enums: TypeScript 6.0, which ts-morph 28 carries,
numbers `TypeFlags` otherwise than 5.9 (64 of 71 values; `ObjectFlags` 1 of 44; `SyntaxKind` none),
and eess-ts answers `getFlags()` in the project's numbering. A condition comparing it with ts-morph
28's `TypeFlags` on a TypeScript 5.9 project would answer wrong with no error: a silent wrong
answer, so 28 does not fit, and the advisories ts-morph 28 would clear stay until
[bug 0734](../0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md) is fixed. The measurements:

- The two adopters, the peer resolved to 28.0.0 (`@ts-morph/common` 0.29.1): `tsc` over the first's 65
  files that import eess 0 errors in 2.5 s (1.0.2 with 27: 0 errors, 2.6 s); its 958 architecture tests
  pass (3 min 40 s); the second, 0 errors, `eess-ts check` the same output apart from the time (a
  configuration finding in both, 0 rules judged).
- `npm audit`: 28's tree holds `minimatch` 11.0.13, outside the advisories' range (7.0.0 to 11.0.7);
  the second adopter went from 4 moderate to none. A lockfile that holds 27 keeps it: npm left 27.0.2
  in place on both adopters until `npm update ts-morph` (or a fresh install) took 28.
- This repository with 28 installed: eess-ts's `src` and tests typecheck with 0 errors; the dogfood
  rule files give the one error they give under 27 (an `.mjs` import with no declarations, not
  ts-morph's); the view's shape read from 28 is ts-morph 27's, kind for kind and member for member.
  Its suite: 3,611 of 3,614 pass. The three are pins to 27 in tests: `ts-morph-shape.test.ts` (the
  file's header names 27.0.2; the shape itself equal), `ts-morph-unloaded.test.ts`'s hoisted case
  (28's TypeScript is not the project's, so eess-ts loads `@ts-morph/common`'s `typescript.js` for its
  kinds, as designed), and `tsconfig.test.ts`'s strict-family tripwire, which reads the TypeScript
  ts-morph carries (6.0.2): recorded as [bug 0733](../0733-the-strict-family-tripwire-reads-the-typescript-ts-morph-carries.md).

## Verification

- [x] Red first: `packages/ts/tests/cli/ts-morph-unresolvable.test.ts`,
      `it('the eess-ts manifest declares ts-morph as a peer and no dependency')` pins `dependencies`
      (no ts-morph), `peerDependencies` (`^27.0.2`), `peerDependenciesMeta` (no entry: not
      optional) and `devDependencies` (`^27.0.2`); red on the 1.0.2 manifest, and red with ts-morph
      made an optional peer (sabotaged by hand).
- [x] eess-ts loads and judges with ts-morph unresolvable: the same file's tests (every exports entry,
      the command line over a rule reading nodes and types, `_project` refused by name), from [bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md).
- [x] The adopters, on this branch's packed eess-ts against the 1.0.2 release, in throwaway worktrees
      (their own `npm ci`, `GIT_DIR` pointed at a missing path, overrides, the first's libraries built as
      its CI builds them; removed after, both repositories' `.git/config` and status as before): Fix,
      "ts-morph 28, measured".
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: the strict-family tripwire → [bug 0733](../0733-the-strict-family-tripwire-reads-the-typescript-ts-morph-carries.md).; ts-morph 28 and its flags → [bug 0734](../0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md).
