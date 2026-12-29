# Bug 1151: a line comment that ends in a space or a tab is no comment of the node after it

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-jsdoc-type-tags`: such a comment is the node's, as in TypeScript's tree, and eess's own rules find it, by the identity 0.16.0 knows it by.
- **Severity:** High. **A false green, in released code** (1.0.0 to 1.1.0): eess's own `comment()` passes over such a comment before a property's value, and a rule's own function that looks for comments is told there is none. Its reach is small in formatted code (41 of the 18,624 source files installed here hold such a comment) and larger where no formatter runs.
- **Origin:** self-found · the comparison of whole files with ts-morph (`native/conformance/replay/ts-files.mjs`), on the way of [bug 1140](./1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md), 2026-12-29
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

**What eess's own rules pass over.** In a class, and before a constant's value, with a space after the last word:

```ts
export class K {
  size =
    // TODO the real size␠
    1
}
```

| rule                                                                         | 0.16.0 | 1.0.0 to 1.1.0  | now |
| ---------------------------------------------------------------------------- | ------ | --------------- | --- |
| `classes(p).should().notContain(comment(/TODO/))`                            | red    | **`0 failing`** | red |
| `moduleNotContain(comment(/TODO/), { scopeToModule: true })`, before a value | red    | **`0 failing`** | red |

**And an accepted finding is known otherwise.** Two comments in a row, in seven places (before a statement and a brace, in an object, a class, …),
asked for the identity of the second one:

| which ends in a space | 1.0.0 to 1.1.0, as 0.16.0 | now    |
| --------------------- | ------------------------- | ------ |
| neither               | 7 of 7                    | 7 of 7 |
| the first             | 6 of 7                    | 7 of 7 |
| the second            | 2 of 7                    | 7 of 7 |
| both                  | 0 of 7                    | 7 of 7 |

So a baseline of 1.0.0 to 1.1.0 can report such a finding once more, and one of 0.16.0 is matched whole. The line of a finding, and an
`eess-exclude` waiver whose comment ends in a space, are right in all of them.

## Root cause

Two functions of the engine found where a node's trivia starts, going back over spaces and then asking whether a comment ends there:
`pos_before`, for the tree a function is handed, and `Trivia::back`, for the place of a finding and for the comments of what a rule searches. A line comment
runs to the end of its line, spaces and all, so after the spaces each stood inside the comment, found none that ends there, and stopped.

## Fix

One function, `back_over_trivia` (`native/crates/eess-ts-native/src/ts_kinds/file.rs`), which both call: it asks whether it stands in a comment that ends before the
node. The first fix mended only `pos_before`. The review of 2026-12-29 found the other: with one mended and not the other, a finding whose earlier
neighbour ends in a space lost the identity 1.1.0 had right. The comparison there was looked at the tree alone, so
`native/conformance/replay/ts-findings.mjs` now compares what eess's own matchers find, and the identities.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-line-comment-that-ends-in-a-space.test.ts`.
- [x] Every accessor of such nodes against ts-morph's own answers, with `\r\n` too: `native/conformance/cases/ts-view/line-comments.json`, 130 nodes.
- [x] Red tests for eess's own rules and for the identities, in the same file: both rules of the first table and the seven places of the second, red on 1.1.0's engine and on the first fix.
- [x] Findings and identities compared with 0.16.0's over 2,023 installed files, among them each of the 50 that hold a line comment ending in a space: 254,395 findings of `comment()` and `call()` and 254,278 identities the same (`native/conformance/replay/ts-findings.mjs`). Seven files differed, none by this: three hold a comment inside a computed name ([bug 1161](./1161-a-computed-name-is-told-without-its-comment-or-its-spaces.md)) and two are `.d.cts` files ([bug 1160](./1160-functions-holds-no-exported-function-or-method-of-a-d-cts-or-d-mts-file.md)), all five the same since those were fixed; one is not read, one does not parse. A waiver whose comment ends in a space holds.

Deferred: none
