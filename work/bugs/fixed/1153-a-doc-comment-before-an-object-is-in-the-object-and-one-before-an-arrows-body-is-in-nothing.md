# Bug 1153: a doc comment on the line before an object is in the object, and one before a function's body is in nothing

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-jsdoc-type-tags`: a doc comment is in the nodes TypeScript has it in, and in no other.
- **Severity:** Medium, an honesty gap: a rule's own function is told something untrue of the tree, and nothing says so. One that looks for doc comments is told of one TypeScript gives to no node, and is not told of one before a function's body. No finding of eess's own, nor its line or identity, moves by it.
- **Origin:** self-found · the comparison of whole files with ts-morph (`native/conformance/replay/ts-files.mjs`), on the way of [bug 1140](./1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

```js
var Target =
  /** @type {const} */
  {
    auto: 'auto',
  }
```

TypeScript's parser gives an object literal no doc comment: the comment is trivia there. On 1.0.0 to 1.1.0 the object's first child
was a `JSDoc` node, so `getChildren()` had one more than ts-morph's and `getDescendants()` held the comment's nodes. Two
more places answered alike, and one the other way round:

| a doc comment on the line before | TypeScript, 0.16.0 | 1.0.0 to 1.1.0                    |
| -------------------------------- | ------------------ | --------------------------------- |
| an object literal                | in no node         | in the object                     |
| `default:` of a `switch`         | in no node         | in the clause                     |
| `x => 1`                         | in the function    | in the function and its parameter |
| the body of a function, a block  | in the block       | **in no node**                    |

Of the 27,505 source files installed with this repository and with React, Next and Node's types 4 hold one.

**No finding moves.** Twenty findings of `call()`, `property()`, `expression()` and `comment()` over the five forms have the same lines
and the same identities in a baseline of 1.0.7 and of this tree.

## Root cause

Which nodes have doc comments is written down node by node in the engine (`open_documented`), and four were written down wrong. What
TypeScript does is where its parser asks `hasPrecedingJSDocComment()`: `parseObjectLiteralExpression` and `parseDefaultClause` do not,
`parseSimpleArrowFunctionExpression` asks for the function alone, and `parseBlock` asks, for a function's body too.

## Fix

The four as TypeScript has them (`native/crates/eess-ts-native/src/ts_kinds.rs`). Then a doc comment was put before every node of 22
short files, one at a time, on the line before it and on its own line: 372 files, 31,873 nodes, each as ts-morph has it.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-comment-before-an-object.test.ts`, its four cases red on the engine before.
- [x] Every accessor of such nodes against ts-morph's own answers: `native/conformance/cases/ts-view/comments-before-nodes.json`, 316 nodes.
- [x] A baseline of 1.0.7 over such a file is matched whole.

Deferred: none
