# Bug 0737: a property's readonly check flag is read as TypeScript 5.9 numbers it

## Status

- **State:** Draft — found by reading; not measured against a TypeScript that renumbers it.
- **Severity:** Medium — a wrong `isPropertyReadonly` answer is possible on a project whose TypeScript
  numbers `CheckFlags.Readonly` otherwise; whether any release does is not measured.
- **Origin:** self-found · the enforcement review of
  [bug 0734](./fixed/0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)
- **Reported:** 2026-12-15

## Symptom

`readonlyOf` (`packages/ts/src/native-types.ts`) tests a symbol's `links.checkFlags` against the number
`8`, TypeScript 5.9's `CheckFlags.Readonly`. Since
[bug 0725](./fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md) the checker is
the project's own TypeScript, which may be 6.0 or later. The value never crosses the view, so
[bug 0734](./fixed/0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)'s
translation does not apply; it is read with the wrong table if the producer numbers it otherwise.

## Reproduction

Not yet: compare `require('typescript').CheckFlags.Readonly` across 5.9.3 and 6.0.2 first. If they are
equal, the defect is latent, and the fix is still to read it from the checker's TypeScript.

## Root cause

A number written in the source where the checker's TypeScript has the name.

## Fix

Read `c.ts.CheckFlags.Readonly` from the checker's TypeScript, or refuse by name where it has none.

## Verification

- [ ] Measured: the two TypeScripts' `CheckFlags.Readonly`.
- [ ] Red test written first, if they differ.
- [ ] `npm run validate` green.

Deferred: none
