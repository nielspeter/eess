# Bug 0162: A folder-shaped `shared` glob makes `strictBoundaries` falsely flag, with no diagnostic

## Status

- **State:** Fixed — 2026-12-09. Already fixed before 8595143: repro/0162 shows stock and native
  both emit preset/boundaries/shared-discovery naming '**/src/shared' and the '/**' fix; the guard
  is packages/ts/src/presets/boundaries.ts ([bug
  0339](./0339-globs-match-nothing-when-the-project-sits-under-a-dot-directory.md)).
- **Severity:** Medium — false red, and silent. A legitimate import is reported
  as a boundary violation and nothing indicates the cause is the glob.
- **Origin:** self-found · [fold audit](../../fold-audit-2026-08-19.md)
  (ts-archunit bug 0023)
- **Reported:** 2026-08-19

## Symptom

`strictBoundaries({ shared: [...] })` accepts the `shared` globs raw. A
folder-shaped spelling — `'**/src/shared'`, without the trailing `/**` —
matches no files, so imports of genuinely-shared modules are flagged as
cross-boundary violations. No configuration finding is emitted.

## Reproduction

Against `packages/ts/dist`, billing/reporting/shared fixture:

| `shared` value            | shared import       | config findings                           |
| ------------------------- | ------------------- | ----------------------------------------- |
| `['**/src/shared/**']`    | passes              | 0                                         |
| `['**/no-such-dir/**']`   | flagged             | 2 (from `shared-isolation`'s non-vacuity) |
| **`['**/src/shared']`\*\* | **falsely flagged** | **0**                                     |

Row 3 is the bug: wrong result, and silent. Row 2 shows the only diagnostic
that exists fires incidentally, from a different rule's zero-examined guard,
and does not cover the folder-glob case.

## Root cause

`packages/ts/src/presets/boundaries.ts` passes the `shared` option through
without normalising or validating its shape. Upstream added a
`preset/boundaries/shared-discovery` rule whose whole purpose is to make a
`shared` glob that resolves to nothing visible; eess has no such rule id
(`RULE_IDS`, `boundaries.ts:28-34`).

Predates [plan 0088](../../plans/completed/0088-fold-ts-archunit-into-eess.md)'s fold. See the [fold audit](../../fold-audit-2026-08-19.md).

## Fix

Add the discovery guard: if a `shared` entry matches zero files, emit a
configuration finding naming the glob and the likely fix (`/**`), rather than
letting the emptiness express itself as boundary violations elsewhere.

Consider also whether folder-shaped globs should be normalised rather than
merely reported — but a silent normalisation hides an author's mistake, so
reporting is likely the honest default. Record the ruling here.

## Verification

- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ Red test first: `shared: ['**/src/shared']` emits a
      configuration finding naming the glob. Fails today.
- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ Red test: the legitimate shared import is **not** flagged
      once the glob resolves.
- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ Control: a correct `'**/src/shared/**'` emits no
      configuration finding.
- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ Vacuity control: the fixture's shared import is genuinely
      cross-boundary absent the `shared` allowance, so row 1 passing is meaningful.
- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ `npm run validate` green.

Deferred: none.
