# Bug 0743: a type's `compilerType` answers `undefined` for its flags

## Status

- **State:** Draft — reproduced on 1.0.3; no red test.
- **Severity:** High — a custom condition that reads `type.compilerType.flags` or
  `symbol.compilerSymbol.flags` can pass over what it exists to catch, with no error and with one ts-morph
  version installed. Both are public members of ts-morph.
- **Origin:** self-found · the enforcement review of
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
- **Reported:** 2026-12-16

## Symptom

On the native view `type.compilerType` and `symbol.compilerSymbol` are functions, and their `flags` is
`undefined`. `type.compilerType.flags & TypeFlags.Union` is then `0`, so a rule that forbids a union
passes. [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6
says the view never returns `undefined` for a missing method.

## Reproduction

One project, ts-morph 28, and the same with 27. A condition over
`export class A { u: string | number = 1 }` reads
`(c.getProperties()[0].getType().compilerType.flags & TypeFlags.Union) !== 0`: false. With ts-morph's own
`Project` it is true. `typeof type.compilerType` is `function`, and `typeof type.compilerType.flags` is
`undefined`; a symbol's `compilerSymbol` the same.

## Root cause

`refusing()` (`packages/ts/src/native-read.ts`) answers a member the view does not have with a function
that refuses when it is called. ts-morph's `compilerType` and `compilerSymbol` are properties, so nothing
calls it, and reading a member of that function is an ordinary `undefined`. A node's `compilerNode` has
its own getter, which refuses each member by name; a type's and a symbol's have none.

## Fix

Not built. Give a type's `compilerType` and a symbol's `compilerSymbol` the guard `compilerNode` has, or
let what `refusing()` answers refuse a member read as well as a call, which covers every property
ts-morph has and the view does not.

## Verification

- [ ] Red test written first: both members, through `eess-ts check`, refused by name.
- [ ] The view's other properties ts-morph declares (not methods), listed and refused.
- [ ] `npm run validate` green.

Deferred: none
