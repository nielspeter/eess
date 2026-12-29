# Bug 1154: `functions()` passes over a comment that follows another one on its line

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-jsdoc-type-tags`: a function's own comments are the ones TypeScript gives it.
- **Severity:** High. **A false green, in released code** (1.0.0 to 1.1.0): `functions(p).should().notContain(comment(/TODO/))` and `noStubComments()` pass over a comment they forbid.
- **Origin:** self-found · the comparison of what eess's own matchers find with 0.16.0's findings (`native/conformance/replay/ts-findings.mjs`), written for the review of [bug 1151](./1151-a-line-comment-that-ends-in-a-space-is-no-comment-of-the-node-after-it.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

```ts
export class Cache {
  /** The size. */ // TODO count the keys too
  size() {
    return 1
  }
}
```

`functions(p).should().notContain(comment(/TODO/))` is red on 0.16.0 and `0 failing` on 1.0.0 to 1.1.0. The same for a block comment before it
(`/* why */ // TODO …`), for a function at the top of a file, and after a function: `} /* why */ // TODO …`. `modules()` and `classes()` find it.

Of the 27,505 source files installed with this repository and with React, Next and Node's types, 18 hold one that `functions()` passed over.

## Root cause

`functions()` told a function's own comments by hand (`comment_lines`, `native/crates/eess-ts-native/src/functions.rs`): one before the function counted only
where nothing but spaces stood before it on its line, and one after it only where nothing but spaces stood between. Another comment there is
something. TypeScript's `getLeadingCommentRanges` and `getTrailingCommentRanges` go on over it, and so does the reader every other rule uses.

## Fix

`functions()` asks that reader (`Trivia::own`, `native/crates/eess-ts-native/src/ts_kinds/file.rs`).

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-comment-after-another-on-its-line.test.ts`, six places, each as 0.16.0 finds it, red on 1.1.0's engine.
- [x] No other finding moves: the comparison of 2,023 whole files in [bug 1151](./1151-a-line-comment-that-ends-in-a-space-is-no-comment-of-the-node-after-it.md).

Deferred: none
