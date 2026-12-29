# Bug 1161: a computed member's name is told without the comment or the spaces in its brackets

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-jsdoc-type-tags`: the name is the text from `[` to `]`, as in TypeScript's tree and in 0.16.0.
- **Severity:** Medium, an honesty gap. A rule that selects by such a name selects otherwise than on 0.16.0, and a finding is known by another identity. No finding is passed over by it.
- **Origin:** self-found · the comparison of what eess's own matchers find with 0.16.0's findings (`native/conformance/replay/ts-findings.mjs`), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

<!-- prettier-ignore -->
```ts
export class K {
  [/* why */ X]() {}
  [ X ] = () => {}
  [X]() {}
}
```

0.16.0 names the three `K.[/* why */ X]`, `K.[ X ]` and `K.[X]`. On 1.0.0 to 1.1.0 each was `K.[X]`: in `haveNameMatching`, in a finding's message, and in
the identity a baseline knows it by, where the three were told apart by a count (`#2`, `#3`) that moves when one of them does. Three of 2,023 installed
files hold a comment in such a name.

**An accepted finding in such a member comes back once**, for a baseline of 1.0.0 to 1.1.0. One of 0.16.0 is matched.

## Root cause

Six places of the engine told a member's name, each on its own, and five of them from the expression in the brackets with brackets put around it. The
sixth looked for the brackets over spaces, and gave no name where a comment stands.

## Fix

One owner, `native/crates/eess-ts-native/src/computed_key.rs`. An overload signature is still told by the expression alone, since `[X]` and `[ X ]` are one member.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-computed-name-is-its-text.test.ts`, by name and by the identity from `functions()`, `classes()` and `modules()`; its four tests red on the engine before.
- [x] The brackets are found over comments that hold brackets, comments and line breaks: `a_computed_name_runs_from_bracket_to_bracket_over_spaces_and_comments`.
- [x] The three installed files that differed from 0.16.0 by this have the same findings and identities now (`native/conformance/replay/ts-findings.mjs`).

Deferred: none
