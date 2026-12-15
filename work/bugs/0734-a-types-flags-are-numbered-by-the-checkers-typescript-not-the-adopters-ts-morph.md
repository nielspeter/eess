# Bug 0734: a type's flags are numbered by the checker's TypeScript, not the adopter's ts-morph

## Status

- **State:** Draft — the enums are compared and the code path read on `fix/0725-eess-ts-without-ts-morph`;
  no red test, and no adopter rule over flags measured.
- **Severity:** High — a condition comparing a type's flags with ts-morph's `TypeFlags` can answer
  wrong with no error, and so pass over what it exists to catch.
- **Origin:** self-found · the adopter review of
  [bug 0732](./fixed/0732-eess-ts-installs-ts-morph-for-its-types.md)
- **Reported:** 2026-12-15

## Symptom

`Type.getFlags()` and `Type.getObjectFlags()` on eess-ts's view answer the numbers of the TypeScript
the checker reads with: since
[bug 0725](./fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md), the
project's own `typescript`. An adopter's condition compares them with the `TypeFlags` it imports from
its ts-morph (`type.getFlags() & TypeFlags.Union`), whose numbers are the TypeScript ts-morph carries.
Where the two TypeScripts number the flags otherwise, the comparison is silently wrong.

## Reproduction

The enums of TypeScript 5.9.3 (the repository's) and 6.0.2 (`@ts-morph/common` 0.29.1, ts-morph
28's), compared name by name: `TypeFlags` 64 of 71 values differ; `ObjectFlags` 1 of 44;
`SyntaxKind`, `SymbolFlags`, `NodeFlags`, `ModifierFlags` and `TypeFormatFlags` none. So:

- ts-morph 28 on a project on TypeScript 5.9: why
  [bug 0732](./fixed/0732-eess-ts-installs-ts-morph-for-its-types.md) keeps the peer at `^27.0.2`;
- ts-morph 27 on a project on TypeScript 6: the same mismatch the other way, which
  [bug 0725](./fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md) opened
  (on 1.0.2 the checker was ts-morph's own TypeScript, so its flags were ts-morph's numbers).

## Root cause

The view numbers a node's kind as the adopter's ts-morph numbers it
([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6), translating by
name; a type's flags are handed out as the checker's numbers, untranslated.

## Fix

Not built; a decision. Answer `getFlags()` and `getObjectFlags()` in the numbering of the adopter's
ts-morph (each single-bit flag translated by its name, as kinds are), or refuse them by name where the
two numberings differ. Then admit ts-morph 28 in the peer range, with a CI run on it.

## Verification

- [ ] Red test written first: a condition testing `getFlags() & TypeFlags.Union` from ts-morph over a
      project whose TypeScript numbers the flags otherwise.
- [ ] `npm run validate` green.

Deferred: none
