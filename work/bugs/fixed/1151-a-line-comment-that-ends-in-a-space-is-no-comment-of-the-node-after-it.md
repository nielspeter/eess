# Bug 1151: a line comment that ends in a space or a tab is no comment of the node after it

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-jsdoc-type-tags`: such a comment is the node's, as in TypeScript's tree.
- **Severity:** High. **A false green, in released code** (1.0.0 to 1.0.7): a rule's own function that looks for comments is told there is none, and passes over what it forbids. Its reach is small in formatted code (41 of the 18,624 source files installed here hold such a comment) and larger where no formatter runs. No line that eess reports and no waiver is wrong by it (below).
- **Origin:** self-found · the comparison of whole files with ts-morph (`native/conformance/replay/ts-files.mjs`), on the way of [bug 1140](../1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`// TODO one ` with a space after its last word, then `export const b = 2`:

| asked in a rule's own function                                    | 0.16.0                  | 1.0.7                                    |
| ----------------------------------------------------------------- | ----------------------- | ---------------------------------------- |
| the statement's `getLeadingCommentRanges()`                       | the comment             | **none**                                 |
| the comment's own node, in `getDescendants()` and `getChildren()` | there                   | **missing**, if no other comment follows |
| the statement's `getPos()` and `getFullText()`                    | from before the comment | from after its last word                 |
| a doc comment before the line comment                             | the statement's         | **missing**                              |
| the statement's `getStart()` and `getStartLineNumber()`           | right                   | right                                    |

**What eess reports itself.** Fourteen findings of `comment()` and `call()` over a file with such comments in every place, and one
`eess-exclude` waiver written so: the same findings, on the same lines, and the waiver holds, on 1.0.7 as on 0.16.0.
**But an accepted finding is known otherwise**: five of the nine `comment()` findings have another identity in a baseline
1.0.7 wrote than in one of 0.16.0. This tree gives 0.16.0's, so a baseline of 1.0.0 to 1.0.7 reports such a finding once more.

## Root cause

`pos_before` (`native/crates/eess-ts-native/src/ts_kinds.rs`), which finds where a node's trivia starts, goes back over spaces and then asks
whether a comment ends there. A line comment runs to the end of its line, spaces and all, so after the spaces it stood inside
the comment, found no comment that ends there, and stopped.

## Fix

It asks whether it stands in a comment that ends before the node.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-line-comment-that-ends-in-a-space.test.ts`.
- [x] Every accessor of such nodes against ts-morph's own answers, with `\r\n` too: `native/conformance/cases/ts-view/line-comments.json`, 130 nodes.
- [x] Findings, lines, a waiver and a baseline compared on 0.16.0, 1.0.7 and this tree (above).

Deferred: none
