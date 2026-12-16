# Bug 0743: a type's `compilerType` answers `undefined` for its flags

## Status

- **State:** Fixed — 2026-12-16, on `fix/0743-compiler-type-flags`: a member of ts-morph the native view
  lacks is refused by name, read as a property as well as called.
- **Severity:** High — a custom condition that reads `type.compilerType.flags` or
  `symbol.compilerSymbol.flags` can pass over what it exists to catch, with no error and with one ts-morph
  version installed. Both are public members of ts-morph.
- **Origin:** self-found · the enforcement review of
  [bug 0736](./0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
- **Reported:** 2026-12-16 · **Fixed:** 2026-12-16

## Symptom

On the native view `type.compilerType` and `symbol.compilerSymbol` are functions, and their `flags` is
`undefined`. `type.compilerType.flags & TypeFlags.Union` is then `0`, so a rule that forbids a union
passes. [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6
says the view never returns `undefined` for a missing method.

## Reproduction

One project, ts-morph 28, and the same with 27. A condition over
`export class A { u: string | number = 1 }` reads
`(c.getProperties()[0].getType().compilerType.flags & TypeFlags.Union) !== 0`: false. With ts-morph's own
`Project` it is true. `typeof type.compilerType` is `function`, and `typeof type.compilerType.flags` is
`undefined`; a symbol's `compilerSymbol` the same.

## Root cause

`refusing()` (`packages/ts/src/native-read.ts`) answered every member the view does not have with a
function that refuses when it is called. ts-morph's `compilerType` and `compilerSymbol` are properties, so
nothing called it, and reading a member of that function is an ordinary `undefined`. The guard did not
know which of ts-morph's members are properties, or which a type or a symbol has at all.

## Measured

Read from the declarations of ts-morph 27.0.2 and 28.0.0 (277 classes, 227 of them nodes), which are alike
here, against the view of 3c2d1019, which is 1.0.3 in this. The view hands out five kinds of ts-morph's objects, and eess-ts's own
`ArchFunction`, whose members are all answered.

| the view of    | properties ts-morph declares              | 1.0.3 answered                                 | methods | silent methods                                 |
| -------------- | ----------------------------------------- | ---------------------------------------------- | ------- | ---------------------------------------------- |
| `Node`         | `compilerNode`                            | right: an object that refuses each member      | 723     | `remove`, `setOrder` of a comment: `undefined` |
| `Type`         | `compilerType`                            | a function: wrong in silence                   | 72      | none                                           |
| `Symbol`       | `compilerSymbol`                          | a function: wrong in silence                   | 27      | none                                           |
| `CommentRange` | `compilerObject`                          | `undefined`: wrong in silence, behind no guard | 7       | `getSourceFile`, `wasForgotten`: `undefined`   |
| `Project`      | `compilerOptions`, `manipulationSettings` | a function: wrong in silence                   | 37      | none                                           |

Six properties: one right, five silent. Every other method the view lacks was refused when called.

Two uses of a member that read nothing were wrong too. `in`, over one node of each of 186 kinds: of 23,969
methods ts-morph's nodes have, 17,212 were not `in` the view, and 17,051 a node does not have were, because
the view answers them for another kind (`'getName' in sourceFile`). And `Node.isNode()` was true of a type,
a symbol, a project and an `ArchFunction`, since it asks for a `compilerNode` and got a function.

## Fix

One mechanism, the guard every view stands behind (`refusing()`): it asks what ts-morph's object has by the
name, from the shape file read from ts-morph itself (`packages/ts/src/ts-morph-shape.ts`, now with the members
of `Type`, `Symbol`, `CommentRange` and `Project`, and which of them all are getters).

- **A property** is refused when it is read: truth, `typeof`, `===`, destructuring and `?.` read it, so each
  refuses.
- **A method** stays a function that refuses when it is called. Refusing the read would break a right rule:
  ts-morph's own `Node.hasStructure(node)` is `typeof node.getStructure === 'function'`.
- **A name ts-morph's object does not have** is `undefined`, as on ts-morph's, of every view. The first round
  refused it on a type, a symbol and a project, since a later ts-morph may add it; see
  [Names ts-morph does not have](#names-ts-morph-does-not-have).
- **`in`** answers as ts-morph's object does.
- **A comment range** refuses each member it lacks itself, made from the same shape file. It stands behind no
  proxy, which `structuredClone()` refuses, so it prints, serialises and clones as it did and as ts-morph's does.
- **A node's `compilerNode`** stays an object, because `Node.isNode()` reads it, now one per view of a node,
  so `===` holds; `in`, a spread, `Object.keys()` and `JSON.stringify()` of it are refused as a read is.

Raw compiler values are not answered: they carry the checker's numbering, which
[bug 0734](./0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md) and
[bug 0736](./0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
keep out.

A comment guard of ts-morph's (`Node.isCommentStatement()` and four more) reads `compilerNode._commentKind`,
which only ts-morph's comment nodes have: the stand-in answers `undefined` for every other node, and still
refuses on a comment. They refused every node before.

**A right answer this brought**: a builder of the adopter's own that hands `ArchFunction`s to
`crossProject()` was refused (`getKindName() on the function …`), because a function was taken for a node.

### Names ts-morph does not have

The enforcement review found that the first round refused right rules: lodash, underscore and Ramda read
`length` of any value, to learn whether it is a list, and `R.flatten()` over types was refused where 1.0.3 found
the violation. A list of such names was to be completed, so 72 libraries and Node's own functions were each
handed a type, a symbol, a project, a comment range and an `ArchFunction`, in 17 argument shapes: 446,080 calls.
Among those that 1.0.3 completed without a refusal, that complete with `undefined` too, and that the first round refused, 21,363 calls
read 218 names: `length`, `message`, `next`, `0`, `size`, `value`, `lift` (rxjs), `isMobXAtom`, `isBigNumber`.
Each library adds its own, so no list of them is complete.

One rule decides each: what does ts-morph's own object answer? For all of them, `undefined`. So the guard holds
no list, and asks the shape file only. Twelve of the libraries were run again over it: of 93,372 calls, none is
refused that 1.0.3 did not refuse.

**The trade.** A member a later ts-morph adds to a type, a symbol or a project is `undefined` until the shape file
has it, as it already was on a node. 1.0.3 refused such a method by name when it was called; now the call is
JavaScript's `TypeError`, and `type.laterMethod?.()` is silent. Such a property was silent in 1.0.3 too. What
holds it is the tests: every class of ts-morph 27.0.2 and 28.0.0 in the required `test` job, and the newest 28 in
`ts-morph-28`, required too. That one runs on pull requests only, so a newly published ts-morph is seen at the next
pull request, and an adopter can install it before eess-ts has a release that knows it.

### What is not refused

- `node instanceof ClassDeclaration` and `node.constructor.name`, wrong in silence:
  [bug 0748](../0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md).
- A member a ts-morph newer than the shape file adds: `undefined`, and not `in` the view.
- ts-morph's internal fields (`_context`), which it does not declare, on a node: `undefined`.
- Reflection (`Object.getOwnPropertyDescriptor()` of a view's prototype): the view's class, not ts-morph's.

## Verification

- [x] Red test written first: both members, through `eess-ts check`, refused by name.
      `packages/ts/tests/cli/compiler-objects.test.ts`, committed red (baf7e522) over 3c2d1019 with
      ts-morph 27 and 28, through the built command line and a script that calls `.check()`: the run was
      green, `1 rule across 1 file · 0 failing`, over a class that breaks the rule. 12 of 14 red.
- [x] The view's other properties ts-morph declares (not methods), listed and refused.
      `packages/ts/tests/core/view-members.test.ts` reads ts-morph's declarations: each property against the
      list above, each method, `in`, each kind of object the view hands out, the uses, the printers, and
      ts-morph's guards. 12 of 12 red before.
- [x] Each branch broken once and its test seen red: 37 rows in the first round, and 19 over the guard as it is
      now. What was green first is pinned, or deleted where nothing reached it.
- [x] The enforcement review's findings, red first (7517085a): a helper that asks each value for a `length`, through the
      command line; a comment range printed, serialised and cloned; ts-morph's comment guards; `haveNameMatching()`
      on a symbol. The shape test reads ts-morph 27 and 28 beside the installed one, so a member added to a class
      the member test's fixture does not hold (a JSDoc tag) is red as well.
- [x] Time, one ts-morph, 3c2d1019 against this, side by side on a loaded machine, the fastest pass of each run:
      eleven members of every node of 12 files (73,113 nodes), median 1,417 ms and 1,313 ms; the types and
      symbols of 13,700 identifiers, 328 ms and 334 ms (fastest 312 ms and 297 ms). No slowdown measured.
      No ts-morph is loaded where it was not (`packages/ts/tests/cli/ts-morph-unloaded.test.ts`).
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.
- [ ] `instanceof`: deferred→[bug 0748](../0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md).

Deferred: [bug 0748](../0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md).
