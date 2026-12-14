# Bug 0732: eess-ts installs ts-morph for its types

## Status

- **State:** Draft — confirmed and measured on `fix/0725-eess-ts-without-ts-morph`; two builds exist
  as patches, neither committed; it waits for the owner's choice, and for a major release if B.
- **Severity:** Medium — every adopter installs ts-morph, and with it the `npm audit` advisories that
  [bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md) took off every
  path eess-ts runs but not out of the install.
- **Origin:** self-found · the types half of
  [bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md), split out on
  its reviews (a bug closes with its PR and cannot defer to itself)
- **Reported:** 2026-12-15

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

[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 10
keeps ts-morph a dependency of eess-ts "for that runtime only", and eess-ts's public types are
ts-morph's. Any removal changes what an adopter installs, and so needs that clause amended.

## Fix

Not built. The owner chose to remove ts-morph (2026-12-14), and asked to stop if adopter code needs an
edit; both builds need one. The choice and its conditions, from the measurements and the reviews of
[bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md):

- **A is rejected** by both reviews: a second, generated type hierarchy that breaks adopter code and
  multiplies typecheck time by about 250.
- **B is viable only as a major release** (RELEASING.md: "From 1.0 every break is a `major`"):
  without the `package.json` edit it fails an adopter's typecheck on upgrade. Before it ships:
  - the view's kind numbers must keep following the adopter's ts-morph where one resolves (both
    builds numbered by the project's `typescript`, which clause 6 does not allow: a
    `Node.isX` guard over a ts-morph of another TypeScript minor would match nothing, unmeasured
    because both adopters are on 5.9);
  - the amendment of clause 10 in its patch describes A ("ships its own types"), and its clause-10
    Enforcement row cites a test that does not exist;
  - the peer range `>=27.0.0` should be `^27.0.0`;
  - an adopter who imports nothing of ts-morph, with `skipLibCheck` on and ts-morph not installed, gets
    `any` for eess-ts's node types: unmeasured;
  - the patch's manifest rewrite turns `description`'s em dash into an escape: write it unescaped.
- **Neither** keeps the advisories in every adopter's install.

The patches are `step2-A-own-types.patch` and `step2-B-optional-peer.patch`, kept beside the build
folder of [bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md).

## Verification

- [ ] Red test written first: the eess-ts manifest lists no ts-morph among its dependencies, and a rule
      over ts-morph guards answers as before with ts-morph of another TypeScript minor.
- [ ] `npm run validate` green.

Deferred: none
