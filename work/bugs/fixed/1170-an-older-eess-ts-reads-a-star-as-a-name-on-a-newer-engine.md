# Bug 1170: an older eess-ts reads `*` as a name on a newer engine

## Status

- **State:** Fixed — 2026-12-29, on the branch `an-older-host-on-a-newer-engine`: `getName()` and `getAliasNode()` of a name in an `@import` over several lines answer the name again in eess-ts 1.0.0 to 1.1.0. Two rarer answers stay wrong there and are right from 1.2.0 on ("What stays").
- **Severity:** Medium. **A false green, in released packages**, for a rule with a function of its own that reads the names of such an `@import`, and only where an eess-ts before 1.2.0 runs on engine 1.3.0.
- **Origin:** the review of the release 1.1.1 (pull request #533), 2026-12-29, read from the version ranges and the diff; reproduced here by the released packages.
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

A rule's own function reads the names a file imports in a comment:

```js
/**
 * @import {
 *   Allowed,
 *   Forbidden
 * } from './types.js'
 */
```

| installed today by `npm i @nielspeter/eess-ts@…` | engine | `getName()` of each    | findings of a rule against `Forbidden` |
| ------------------------------------------------ | ------ | ---------------------- | -------------------------------------: |
| 1.0.0, 1.0.7, 1.1.0, each on its own engine      | —      | `Allowed`, `Forbidden` |                                      1 |
| 1.0.0, 1.0.7, 1.1.0, as npm installs them        | 1.3.0  | **`*`, `*`**           |                                  **0** |
| 1.2.0                                            | 1.3.0  | `Allowed`, `Forbidden` |                                      1 |

**A lockfile does not keep it away.** In a project with eess-ts 1.1.0 and eess-md 1.1.0, `npm i @nielspeter/eess-md@1.1.1` takes the engine from 1.2.0
to 1.3.0 under eess-ts 1.1.0, which stays, and the rule goes from 1 finding to 0. eess-md's changelog says that the package holds its changelog.

## Root cause

Every eess-ts of version 1 depends on the kernel by a caret range (`^1.0.0`, `^1.0.6`, `^1.1.0`), and each kernel pins its engine exactly. So any eess-ts of
version 1 runs on any later engine of version 1, and nothing between the two says which form of a file's view the engine writes or the host reads.

[Bug 1140](./1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md) gave an `@import` in a comment its nodes. The `*` that starts a comment's line is a node
there too, an `AsteriskToken` inside the specifier, as ts-morph has it. The engine writes it and eess-ts 1.2.0 passes over it (`SPECIFIER_KEYWORDS`,
`packages/ts/src/native-view.ts`). An older eess-ts takes a specifier's first child that is no keyword and no comment for its name.

## Fix

The engine names that `*` in the view's `kinds` as what an older eess-ts passes over, a piece of comment (`MultiLineCommentTrivia`), and sends the list as it
is beside it, `exactKinds`, only where the two differ (`kind_shown`, `native/crates/eess-ts-native/src/host_view.rs`). eess-ts reads `exactKinds` where it is
sent, for a node's name and for its number. No node is left out or moved, since the engine names a rule's elements to the host by their place in the walk.

**What it costs**, in every eess-ts up to 1.2.0, for none knows `exactKinds`: the `*` itself is a comment there where it was an `AsteriskToken`. The right names come with it. Of the example
above, asked of 1.0.0, 1.0.7, 1.1.0 and 1.2.0 alike:

| a function that reports each…            | engine 1.3.0            | this engine                                                                                |
| ---------------------------------------- | ----------------------- | ------------------------------------------------------------------------------------------ |
| `AsteriskToken`                          | 3 findings, lines 3 4 5 | **1 finding**, line 5                                                                      |
| block comment (`MultiLineCommentTrivia`) | none                    | refused by name: `no node of kind MultiLineCommentTrivia at 18..19` (`operation-not-read`) |

The second fails closed, and stays: the engine looks for the node by the kind it has, and not by the one it was shown as.

### What stays

Both are right in eess-ts 1.2.0. Neither was met in real code. For both: upgrade eess-ts to 1.2.0.

- `isTypeOnly()` of the import **clause** of a comment's `@import` answers `false`; it is `true`. A rule "every import is type-only" that asks each `ImportClause` reports
  `/** @import { A } from './a.js' */`, and one that searches for type-only imports misses it.
- A name written as a **string** in a comment's `@import` comes with its quotes: `/** @import { 'a b' as x } from './a.js' */`, `getName()` answers `'a b'` and not `a b`.

The older host works both out from the nodes it is sent, and the nodes are right: there is no list to name them otherwise in. Nor can the engine answer an
older host as engine 1.2.0 did, which built no view of such a file: a request of eess-ts 1.2.0 holds nothing that one of 1.1.0 lacks. Every request and every
answer of both was written down for one rule over one engine, and they are the same byte for byte up to the first answer the fault itself changes.

## Is there another?

Each of eess-ts 1.0.0, 1.0.7 and 1.1.0 was run on engine 1.3.0 and on its own engine, and eess-ts 1.2.0 on 1.3.0. An answer of the mix that is neither the
one of its own engine nor the one of 1.2.0 is a misreading.

| what was read                                                                         | misreadings                           |
| ------------------------------------------------------------------------------------- | ------------------------------------- |
| 39 JSDoc tags with a line break at every place, 521 files, every answer of every node | the three above                       |
| 120 files of written comments; 249 files of syntax forms                              | the second and third above; none      |
| 100 real files with comments, 70 of sources, 70 declaration files                     | none; none; the second above          |
| the type and the symbol of every node of the syntax forms and the sources             | none                                  |
| 1,469 recorded rule files and 382 recorded cases of its host                          | none                                  |
| eess-md 1.0.0 and 1.0.5, the recorded host cases                                      | none                                  |
| eess-mermaid 1.0.0, the recorded runs of its command (17)                             | none                                  |
| eess-crossvalidate 1.0.0 and 1.0.6, a function that answers a value of the wrong kind | none: refused by name, as it is today |

One thing beside them, no wrong verdict: eess-ts 1.0.0, in a process where a file is edited and nothing is reset, hands a rule's functions the new text while
`getSourceFiles()` outside the rule still has the old one. On its own engine both were old.

What would have found it before the release, and what is to keep the next one out, is [spike 1173](../../spikes/1173-an-older-dialect-on-a-newer-engine.md).

## Verification

- [x] Red first by the released packages: the table under "Symptom", each installed by npm today, and the project whose eess-md alone was updated. On the mended engine
      the three older ones answer `Allowed`, `Forbidden` and the rule has its finding.
- [x] `native/crates/eess-ts-native/src/host_view/tests.rs` · `the_star_in_an_imports_specifier_is_a_comment_to_an_older_host`: only the `*` inside a specifier is named otherwise,
      not the one before the closing brace, a generator's or a type's; a file without one has no `exactKinds`.
- [x] eess-ts of this tree reads the `AsteriskToken` as ts-morph has it: `packages/ts/tests/a-javascript-file-that-writes-its-types-in-comments-is-read.test.ts`, red where the host
      passes `exactKinds` over.
- [x] The 521 files again on the mended engine: the 28 answers that took the `*` for a name (11 of `getName()`, 17 of `getAliasNode()`) are gone, in all three. What differs is the two limits, and the `*` that is a comment.
- [x] And by its number: the review found `getKind()`, `isKind()` and `getDescendantsOfKind()` reading the list meant for older hosts, so the `*` was a comment to them. The same test holds each node's number and
      a search for each kind against ts-morph, and the `*` found and reported; red before. `native/conformance/replay/ts-view-objects.mjs` compares the numbers too: 7 nodes differed by the old line, none now.

Deferred: the two answers that stay wrong in eess-ts 1.0.0 to 1.1.0 → limits, right from 1.2.0 on; the lasting answer → [spike 1173](../../spikes/1173-an-older-dialect-on-a-newer-engine.md).
