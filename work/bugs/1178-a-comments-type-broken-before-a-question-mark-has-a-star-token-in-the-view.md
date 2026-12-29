# Bug 1178: a comment's type broken before `?` or `...` has a `*` token of its line in the view

## Status

- **State:** Draft. Seen through the public door on eess-ts 1.2.0 and on this tree. No red test is written.
- **Severity:** Low. A function of one's own that walks every node meets an `AsteriskToken` that ts-morph does not have. No name, type or answer of another node was wrong.
- **Origin:** self-found · a run of the replay of whole files (`native/conformance/replay/ts-files.mjs`), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

A type in a comment, broken over two lines right before the `?` of an optional member or the `...` of a rest member:

```js
/**
 * @typedef { { a : string , b
 * ? : number } } T
 */
```

| the node, in `getChildren()`                | ts-morph                                 | the view                                           |
| ------------------------------------------- | ---------------------------------------- | -------------------------------------------------- |
| `b ? : number` (`PropertySignature`)        | `Identifier QuestionToken ColonToken …`  | `Identifier` **`AsteriskToken`** `QuestionToken …` |
| `( a : A , b ? : B )`, broken before `?`    | `Identifier QuestionToken ColonToken …`  | `Identifier` **`AsteriskToken`** `QuestionToken …` |
| `[ a : A , ...b : B ]`, broken before `...` | `DotDotDotToken Identifier ColonToken …` | **`AsteriskToken`** `DotDotDotToken Identifier …`  |

Of 521 written files (39 JSDoc tags, a line break at every place) and 141 of real code, these three differ, each by this one node; 602 are the same and 57 are refused by name.

## Root cause

Not looked into. The `*` that begins the second line belongs to no node there.

## Verification

- [ ] Red test written first, through the public door: the three forms above.

Deferred: none
