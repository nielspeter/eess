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
- **A name ts-morph's object does not have** is refused when read, of a type, a symbol, a comment range, a
  project and an `ArchFunction`, since a later ts-morph may have added it. 1.0.3 answered a function. Of a
  node it is `undefined`, as it was and as ts-morph's is: a rule asks nodes of many kinds for one name.
- **`in`** answers as ts-morph's object does.
- **A comment range** is behind the guard.
- **A node's `compilerNode`** stays an object, because `Node.isNode()` reads it, now one per view of a node,
  so `===` holds; `in`, a spread, `Object.keys()` and `JSON.stringify()` of it are refused as a read is.

Raw compiler values are not answered: they carry the checker's numbering, which
[bug 0734](./0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md) and
[bug 0736](./0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
keep out.

**What prints a view** reads names no ts-morph object has. Recorded over each view: Vitest's `expect` and its
error printer read `asymmetricMatch`, `$$typeof`, `nodeType`, `tagName`, `hasAttribute`, `inspect`,
`toJSON` and two `@@` names; `await` reads `then`. They are answered `undefined`. `util.inspect()` and
`console.log()` read nothing through a proxy. A library that probes another name is refused, loudly.

**A right answer this brought**: a builder of the adopter's own that hands `ArchFunction`s to
`crossProject()` was refused (`getKindName() on the function …`), because a function was taken for a node.

### What is not refused

- `node instanceof ClassDeclaration`, false in silence:
  [bug 0748](../0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md).
- `'name' in view` for a member of a ts-morph newer than the shape file: false. Throwing would break
  `'getKind' in typeOrNode`, how TypeScript narrows a union.
- A member a newer ts-morph adds to a node: `undefined`. The test reads the newest 28 in CI's `ts-morph-28`
  job, so eess-ts's own build fails on it, and an adopter who installs it before that does not see it.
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
- [x] Each branch broken once and its test seen red: 37 rows. 11 were green first: 9 are pinned now, and
      two branches that nothing reached are gone (`constructor` among the names a printer reads, and
      `Symbol.toPrimitive` of a `compilerNode`).
- [x] Time, one ts-morph, 3c2d1019 against this, side by side on a loaded machine, the fastest pass of each run:
      eleven members of every node of 12 files (73,113 nodes), median 1,417 ms and 1,313 ms; the types and
      symbols of 13,700 identifiers, 328 ms and 334 ms (fastest 312 ms and 297 ms). No slowdown measured.
      No ts-morph is loaded where it was not (`packages/ts/tests/cli/ts-morph-unloaded.test.ts`).
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.
- [ ] `instanceof`: deferred→[bug 0748](../0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md).

Deferred: [bug 0748](../0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md).
