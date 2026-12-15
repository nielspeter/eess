# Bug 0733: the strict-family tripwire reads the TypeScript ts-morph carries

## Status

- **State:** Draft — the tripwire's premise is confirmed against the source on
  `fix/0725-eess-ts-without-ts-morph`; the effect on a project on another TypeScript is not measured.
- **Severity:** Medium — a guard that watches a TypeScript the rule does not read.
- **Origin:** self-found · the ts-morph 28 measurement of
  [bug 0732](./fixed/0732-eess-ts-installs-ts-morph-for-its-types.md)
- **Reported:** 2026-12-15

## Symptom

With ts-morph 28 installed in this repository, eess-ts's suite fails
`packages/ts/tests/config/tsconfig.test.ts`,
`it('STRICT_FAMILY tracks the tsc strict family (guard against TS drift)')`:
`expected '6.0.2' to match /^5\.9\./`. The test reads `ts.version` from `ts-morph`, the TypeScript
ts-morph carries.

## Reproduction

`npm install -D ts-morph@28.0.0 -w @nielspeter/eess-ts`, then the test file above: red on the
version line. With ts-morph 27 (the lockfile's) it is green.

## Root cause

`packages/ts/src/tsconfig/strict-family.ts` mirrors TypeScript 5.9's strict family by hand, and the
test pins "the TypeScript minor version" so a TypeScript release forces a re-check. Since
[bug 0725](./fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md) a
project's options are read by the `typescript` the project resolves (any version), and since
[bug 0732](./fixed/0732-eess-ts-installs-ts-morph-for-its-types.md) the adopter chooses ts-morph 27 or 28. The tripwire watches neither: it watches the TypeScript inside the ts-morph eess-ts's tests
installed. A project on a TypeScript whose strict family or `strict` default differs from 5.9's is
judged by the 5.9 list; what that does to `tsconfig().requires(…)` there is not measured.

## Fix

Half built, on the same branch, because it kept eess-ts's suite from running on ts-morph 28
([bug 0734](./fixed/0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)'s record): the tripwire now reads eess-ts's own `typescript`, the one its checker falls back to, not the
one ts-morph carries. Not built: the version range a project may bring, and `tsconfig()` measured on a project on TypeScript 6.

## Verification

- [ ] Red test written first: `tsconfig().requires(…)` over a project on TypeScript 6, answered as
      TypeScript 6 resolves its options.
- [ ] `npm run validate` green.

Deferred: none
