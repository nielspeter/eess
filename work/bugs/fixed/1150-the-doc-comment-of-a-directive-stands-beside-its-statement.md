# Bug 1150: the doc comment of a directive stands beside its statement, not in it

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-jsdoc-type-tags`: the comment is in the statement, as in TypeScript's tree.
- **Severity:** Medium, an honesty gap: a rule's own function is told something untrue of the tree, and nothing says so. No rule of eess's own reads it, and no finding's identity or line moves by it (below).
- **Origin:** self-found · the first run of a comparison of whole files with ts-morph, built for [bug 1140](../1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

```ts
/** A form. */
'use client'
```

Asked in a predicate of one's own, on `@nielspeter/eess-ts` 1.0.0 to 1.0.7:

| asked                                      | 0.16.0                          | 1.0.7                               |
| ------------------------------------------ | ------------------------------- | ----------------------------------- |
| the comment's `getParent()`                | the statement                   | the file (in a function: its block) |
| the statement's `getChildren()`            | the comment, then the string    | **the string alone**                |
| the order of the two in `getDescendants()` | the statement, then the comment | the comment, then the statement     |

It is so of every directive with a doc comment before it, at the head of a file and of a function: `"use strict"`, `"use client"`,
`"use server"`. Of the files installed with this repository 414 open that way.

**A finding does not move.** Thirteen findings of `comment()`, `expression()` and `call()` in three such files, in modules and in
functions: the baseline 1.0.7 writes and the one this tree writes are the same but for the time they were written, and 1.0.7's
matches whole.

## Root cause

`file_tree` (`native/crates/eess-ts-native/src/ts_kinds/file.rs`) and `function_body` (`native/crates/eess-ts-native/src/ts_kinds.rs`) wrote a directive's
comment before they opened its statement. Every other statement is opened first (`open_documented`).

A directive in a namespace is no third place: a file that holds one is still refused by name.

## Fix

Both open the statement first.

**Found by** `native/conformance/replay/ts-files.mjs`, which is new: whole files, each by its own extension, against ts-morph's walk.
The comparison there was, `ts-comments.mjs`, asks each comment alone, before a function, where this cannot be seen.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-comment-before-a-directive.test.ts`, both cases red on the engine before.
- [x] Every accessor of such a file against ts-morph's own answers: `native/conformance/cases/ts-view/directive-comments.json`, 101 nodes.
- [x] A baseline of 1.0.7 over such files is matched whole.

Deferred: none
