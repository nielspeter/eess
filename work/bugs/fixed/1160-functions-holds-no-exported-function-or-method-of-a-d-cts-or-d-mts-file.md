# Bug 1160: `functions()` holds no exported function or method of a `.d.cts` or `.d.mts` file

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-jsdoc-type-tags`: what is a declaration file is asked as TypeScript asks it.
- **Severity:** High. **A false green, in released code** (1.0.0 to 1.1.0): every rule built of `functions()` passes over these functions, whatever it forbids.
- **Origin:** self-found · the comparison of what eess's own matchers find with 0.16.0's findings (`native/conformance/replay/ts-findings.mjs`), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`index.d.cts`:

```ts
/** TODO say what it answers */
export function f(a: string): number
declare function g(): void
export class K {
  m(a: string): number
}
```

`functions(p)` holds `f`, `g` and `K.m` on 0.16.0, in this file as in `index.d.ts`. On 1.0.0 to 1.1.0 it held `g` alone, so
`functions(p).should().notContain(comment(/TODO/))` was `0 failing`. The same for `.d.mts`, and for a declaration of another kind of file, `style.d.css.ts`.
`classes()` and `modules()` were right there.

Of the 2,054 `.d.cts` and `.d.mts` files installed with this repository and with React, Next and Node's types, 22 hold such a function with a comment: 166 findings that 1.1.0 did not have.

## Root cause

A function with no body is held where its file is a declaration file: elsewhere it is an overload's signature. Three places of the reader asked for the ending
`.d.ts`. TypeScript's `isDeclarationFileName` knows `.d.cts`, `.d.mts` and a `.ts` file with `.d.` in its name too, and the crate had that question
already, elsewhere.

## Fix

The three ask `project::is_declaration_file` (`native/crates/eess-ts-native/src/project.rs`), and so does the parameters' reader, whose copy of it is gone. One copy
is left, which is wrong in another way: [bug 1162](../1162-a-folder-with-d-in-its-name-has-every-declaration-exported.md).

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-declaration-file-of-any-extension.test.ts`, the three endings red on the engine before, `.d.ts` and a plain file as they were.
- [x] Those 2,054 files compared with 0.16.0 (`native/conformance/replay/ts-findings.mjs`): 14,794 findings and 14,753 identities the same, and four findings not, in four files with a syntax error ([bug 1163](../1163-a-file-with-a-syntax-error-is-passed-over-whole-and-nothing-says-so.md)).

Deferred: none
