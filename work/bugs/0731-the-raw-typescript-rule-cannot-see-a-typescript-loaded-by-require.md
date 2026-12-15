# Bug 0731: the raw-TypeScript rule cannot see a TypeScript loaded by require

## Status

- **State:** Draft — confirmed against the source on `fix/0725-eess-ts-without-ts-morph`; no red test.
- **Severity:** High — a `gated` row whose rule cannot fail on the code it guards.
- **Origin:** self-found · the architecture review of
  [bug 0725](./fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md)
- **Reported:** 2026-12-14

## Symptom

`eess/adr002-no-raw-typescript` (`arch.rules.ts`) is `notImportFrom('**/node_modules/typescript/**')`
over `packages/*/src`. [Bug 0725](./fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md)
loads `typescript` in `packages/ts/src/native-typescript.ts` with `createRequire(from).resolve('typescript')`
and `createRequire(entry)(entry)`, which no import edge shows, and `check:arch` stays green.
[ADR-002](../../adr/002-ts-morph-ast-engine.md)'s Enforcement row ("All AST/type work via ts-morph,
never the raw `typescript` compiler API", `gated`) is contradicted by the tree, and
[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s clause-6 row
("only the checker module imports `typescript`") is `pending`, its rule not written.

## Reproduction

Add `createRequire(import.meta.url)('typescript')` to any module under `packages/ts/src` other than
the checker's and run `npm run check:arch`: it stays green.

## Root cause

The rule reads import edges, and a module loaded by `require` with a computed or string argument is
no import edge. On `main` nothing loaded `typescript` that way (ts-morph's TypeScript was read through
`loadedTsMorph().ts`, itself a `require` of ts-morph), so the gap was already there for ts-morph and
went unseen.

## Fix

Not built. Clause 6's rule names `native-typescript.ts` and `native-checker.ts` as the host's checker,
and also catches the string forms (`createRequire(…)('typescript')`, `.resolve('typescript')`) outside
them; [ADR-002](../../adr/002-ts-morph-ast-engine.md)'s row becomes `deprecated` and [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s clause-6 row `gated` when it is.

## Verification

- [ ] Red test written first: a module outside the checker that requires `typescript` by string is
      reported.
- [ ] `npm run validate` green.

Deferred: none
