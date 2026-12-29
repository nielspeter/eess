# Bug 1146: a type a rule's own function asks for twice is two objects

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-one-rule-one-tree`: one view of each type and of each symbol, for every checker of one program.
- **Severity:** High. **A false green, in released code** (1.0.0 to 1.0.7): a rule that compares two types with `===`, or keeps them in a `Set` or as a `Map` key, is answered "not the same" for every pair. Where the finding hangs on "the same", it passes over what it forbids; where it hangs on "another", it is red without cause.
- **Origin:** self-found · the fix of [bug 1144](./1144-a-node-a-rules-own-function-keeps-is-not-the-node-the-next-call-is-handed.md), which asked every kind of object a function can reach whether it is one, 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

```ts
export const k = new K()
export const l: K = k
```

In a predicate of one's own, `k.getType() === l.getType()` is true on 0.16.0 and **false on 1.0.7**, also within one call and
also for one variable asked twice.

## Root cause

`Checker.type` (`packages/ts/src/native-checker.ts`) made a new view of TypeScript's type on every read. `Checker.symbol` kept one
for each symbol, but for each checker, and a rule's functions and what is read outside a rule have a checker each over one program.

## Fix

One view of each of TypeScript's own type and symbol objects, whichever checker was asked. Two types are then one object where
TypeScript has one, as on ts-morph:

| two roads to a type                                                                                             | 0.16.0 | 1.0.7 | now |
| --------------------------------------------------------------------------------------------------------------- | ------ | ----- | --- |
| two variables of one class; the class's own type; a return type; a parameter's                                  | one    | two   | one |
| a base type of a class and of its instance's type; an array's element; a type argument; two arrays of one class | one    | two   | one |
| a union's member; a union without its `undefined`; two variables of one alias; a type parameter                 | one    | two   | one |
| `string` twice; two literals of one text                                                                        | one    | two   | one |
| **two object types written alike** (`{ a: number }` twice); a base type and the base class's own type           | two    | two   | two |

The last row is TypeScript's own answer: compare such types by `getText()`.

## Verification

- [x] Red test written first, through the public door: 15 of 16 red on the code before, the sixteenth the row that is two in 0.16.0 as well (`packages/ts/tests/a-type-is-one-object.test.ts`), across two files, two functions, two rules, `subjects()` and `getSourceFiles()`.

Deferred: none
