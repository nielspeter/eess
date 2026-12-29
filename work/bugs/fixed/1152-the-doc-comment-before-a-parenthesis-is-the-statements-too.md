# Bug 1152: the doc comment of a statement that opens with a parenthesis is the statement's, not the parenthesis's

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-jsdoc-type-tags`: the comment is the parenthesis's, as in TypeScript's tree.
- **Severity:** Medium, an honesty gap: a rule's own function is told something untrue of the tree, and nothing says so. No finding of eess's own, nor its line or identity, moves by it.
- **Origin:** self-found · the comparison of whole files with ts-morph (`native/conformance/replay/ts-files.mjs`), on the way of [bug 1140](./1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

<!-- prettier-ignore -->
```js
/** @type {Element} */
(node).title = 'a'
```

TypeScript gives the comment to `(node)`, for that is the cast it says, and none to the statement. On 1.0.0 to 1.1.0 a rule's own
function found it in the statement as well, so twice in the walk; and at the start of a file, before `(function () { … })()`, in the
statement and once in the parenthesis, where TypeScript has both in the parenthesis. Of the 18,624 source files installed here
37 hold such a statement.

**No finding moves.** Eight findings of `comment()` and `call()` over such a file have the same lines and the same identities in a
baseline of 1.0.7 and of this tree.

## Root cause

`parseExpressionOrLabeledStatement` drops the statement's comment where it opens with a parenthesis ("do not parse the same jsdoc
twice"). The engine did not. And at position 0 TypeScript finds a comment both as one after the position and as one before the node, so
the parenthesis has it twice; the engine looked once.

## Fix

Both as TypeScript has them (`statement` and `docs`, `native/crates/eess-ts-native/src/ts_kinds.rs`).

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-comment-before-a-parenthesis.test.ts`, both cases red on the engine before.
- [x] Every accessor of such nodes against ts-morph's own answers, at the start of a file in five ways: `native/conformance/cases/ts-view/parenthesis-comments.json`, 189 nodes.
- [x] A baseline of 1.0.7 over such a file is matched whole.

Deferred: none
