# Bug 1174: a `//` waiver behind a JSX tag on its line is lost

## Status

- **State:** Fixed — 2026-12-29, on `a-waiver-in-jsx-braces`: the slash of a tag begins no regular expression. Reproduced through `eess-ts check` of the released 1.2.0; 0.16.0 reads the text alike.
- **Severity:** High. **A false green, in released code,** where the end of one region and the start of the next stand behind tags. A waiver of one line there is lost instead: that one fails closed, the finding stays red, and nothing says why. Not known to be met. This record first said "Low: it fails closed"; the review of the pull request showed the other.
- **Origin:** self-found · [bug 1171](./1171-a-waiver-in-the-braces-of-jsx-is-not-read.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

A waiver at the end of a line of code covers the line below it. Behind a tag it does not:

```tsx
const icon = <i>x</i> // eess-exclude x/no-bad: why
bad(icon)
```

| what stands before `//`         | the waiver |
| ------------------------------- | ---------- |
| `1`, or `<i />`                 | read       |
| `<i>x</i>`                      | **lost**   |
| `<i a={1} />`, or `<i a="1" />` | **lost**   |

Where two marks of regions stand there, two regions are read as one:

```tsx
// eess-exclude-start x/no-bad: the first
const a = <i>{bad(1)}</i> // eess-exclude-end
bad(2)
const b = <i>x</i> // eess-exclude-start x/no-bad: the second
bad(3)
// eess-exclude-end
```

**exits 0**, and `bad(2)`, which nobody waived, is not said.

## Root cause

`opens_regex` in `native/crates/eess-kernel-native/src/mask.rs` takes a `/` for the start of a regular expression unless a name, a number, `)` or `]` stands before it. In `</i> //` the slash of the tag stands behind `<`, so `/i> /` is blanked as an expression, and with it the first slash of the comment. In `/> //` behind `}` or a quote it is the same.

[Bug 1171](./1171-a-waiver-in-the-braces-of-jsx-is-not-read.md) mended it for `/*` alone, which it could not do without.

## Fix

In both masks, for a rule of eess-ts is read through its own first, and a rule built on the kernel alone through the kernel's:

- **eess-ts** blanks its literals from the parse. What slashes are left in TypeScript or JavaScript begin a comment, divide, or are a tag's, so it blanks each slash that begins no comment. The kernel then has nothing to take for an expression, a division's slash either. A file with a parse error is treated the same, for its literals are those of TypeScript's own recovery. In any other file a slash stays.
- **The kernel,** in a file that may hold JSX, takes no `/` right behind `<` for the start of an expression, and no `/>` behind a value in quotes or in braces. It knows an attribute's braces: `=` stands before them, or a spread begins them. This replaces what [bug 1171](./1171-a-waiver-in-the-braces-of-jsx-is-not-read.md) did for `/*` alone.

The first form of the kernel's half took `/>` behind any brace for a tag's, and the review asked for the other side of that. Behind a block an expression can begin so. There a quote in it (``/>['"`]/``) opened a string and hid the waivers behind it, down to the next backtick, and a `//` in it was read as a waiver nobody wrote. So the braces are told apart, and an expression stands wherever a tag cannot.

Left as it was, in the kernel's mask alone: an apostrophe on the page (`don't`) opens a string for it to the end of the line.

**The first form of eess-ts's half lost waivers in Markdown.** It blanked the slash in every file eess-ts reads waivers of, so `<!-- eess-exclude demo/rule: why -->` named `demo rule`, and waived nothing. The gate `engine/applyfilters-parity` found it in CI, on the pull request: it asks the kernel and eess-ts for the same waivers in a `.md` file. No engine test had an id with a slash outside TypeScript. One has now, for each form of comment and each kind of file: `//`, `{/* … */}` and `<!-- … -->` where each is read, and none in GraphQL, YAML, HTML, CSS or JSON, which the kernel cannot lex.

## Verification

- [x] Red test first, through `eess-ts check`: `packages/ts/tests/cli/a-region-ends-where-it-is-written.test.ts`, the text above and one with a tag that closes itself, both exit 0 before.
- [x] The two masks each on its own: `native/crates/eess-ts-native/src/reader/tests.rs` and `native/crates/eess-kernel-native/src/exclusion_comments.rs`.
- [x] Nine sabotage rows, seven for the kernel's mask and two for eess-ts's, each broken in place and red. The one of the last closed brace was red only once a test held it.
- [x] The engines' tests of the kernel, eess-ts and the seam with the recorded cases: 1,118 passed, none failed. Three answers of `parseExclusionComments` moved, all in `native/conformance/cases/functions/eess-ts/decided.json`: two of stock's newly decided under this record, and one decided under finding 6096 edited in place. In them five lines are read that were not, each a `//` comment behind a tag by TypeScript's own parse; no line that was read is lost.

Deferred: none
