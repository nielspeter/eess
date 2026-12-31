# Bug 1176: eess-ts looks for comments its parser has already found

## Status

- **State:** Fixed — 2026-12-29, on `a-waiver-in-a-hole-of-a-template`: the literals eess-ts blanks are exactly the literals, so that beside them only the file's comments are left, and a file that is no code goes to the kernel as it is. Every text below was reproduced first on eess-ts 1.3.0, of the release v1.2.0.
- **Severity:** High. **A false green, in released code:** the first text below. Not known to be met as a region; a comment in such a place is ordinary.
- **Origin:** self-found · [bug 1171](./1171-a-waiver-in-the-braces-of-jsx-is-not-read.md), [bug 1174](./1174-a-waiver-behind-a-jsx-tag-on-its-line-is-lost.md) and [bug 1175](./1175-a-glob-in-a-line-comment-hides-the-waivers-below-it.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

A waiver is read out of a file in three steps: eess-ts blanks the literals of its parse, then the block comments by a search for `/*`, and the kernel looks through the rest for `//`, stepping over what it takes for a string or a regular expression. Where a step hides the end of one region and the start of the next, two regions become one, and a finding between them is waived by nobody's word.

**In code:**

- **A mark inside a template's `${ … }` was hidden**, since the whole template was blanked, its holes too. Two hidden marks join two regions, and this exited 0 over a `bad(2)` nobody waived:

  ```ts
  // eess-exclude-start x/no-bad: a
  const a = `${
    bad(1) // eess-exclude-end
  }`
  bad(2)
  const b = `${
    // eess-exclude-start x/no-bad: b
    bad(3)
  }`
  // eess-exclude-end
  ```

  A waiver of one line in such a hole did nothing, and its finding stayed.

- **A template type with a hole was not blanked**: below ``type R = `/api/${string}/*` `` every waiver of the file was lost, and its findings stayed.
- **A waiver on the line that names an interpreter was read:** `#!/usr/bin/env node // eess-exclude …` waived the line below, though that line is no comment to anybody.

**In a file that is not code** eess-ts looked for TypeScript's literals and for `/*` too. In Markdown neither means anything:

- a bare glob (`src/*.ts`) in one region of a Markdown page, with a `*/` further down, joined the region to the next;
- a waiver between that glob and that `*/`, or behind an apostrophe on its line, was lost;
- an example of a waiver in a code block was read as a waiver;
- two ids with slashes in one waiver (`a/b, c/d-e`) were read as one, for `/b, c/d` looks like a regular expression.

## Not the way

**The parser's comments, lent to the kernel.** This record's first Fix asked whether eess-ts should lend them, each with its line, as eess-py does ([ADR-012](../../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md), "A comment the kernel cannot lex, lent by its dialect"). Measured against TypeScript's own comments, on 1,984 real files in five variants each: as they are, with a waiver at the end of every line, with globs and apostrophes strewn in, with one character cut, and with one `(` put in. As they are they hold 19,720 comments, in the other four 243,144 to 297,465, and up to 787 of the files do not parse.

| What is read                           | Lost                                                                  | Read, and no comment                         |
| -------------------------------------- | --------------------------------------------------------------------- | -------------------------------------------- |
| eess-ts 1.3.0                          | 252 or 253 waivers, in 43 or 44 files, each in the hole of a template | 7, on a first line that names an interpreter |
| what lies outside the exact literals   | none                                                                  | the same 7                                   |
| the parser's comments, where it parses | none                                                                  | none                                         |

But for those 7 lines, which the fix blanks, the last two are one set. So lending gives nothing more, and it needs a second way beside it: of a file with a parse error eess-ts has TypeScript's literals and no comments. The parser is asked for what it knows for certain, the literals, and one way serves a sound file and a broken one.

**An error at a `-start` met inside an open region of the same rule.** In each text of the four records the second `-start` was hidden with the first `-end`, so it would have been met by nothing. Where the `-end` alone is hidden, the run is red.

## Fix

In `native/crates/eess-ts-native/src/reader.rs` and its reading of what does not parse, `native/crates/eess-ts-native/src/reader/tsx_mask.rs`:

- **A template blanks its own text,** from delimiter to delimiter, and a template type the same. What its holes hold is code: a string there is blanked as a string, and a comment is left.
- **The line that names an interpreter is blanked.**
- **A file that is not TypeScript or JavaScript goes to the kernel with no mask of eess-ts's,** a `.vue` or `.svelte` file too, which the kernel reads as code. Of 10,881 waivers in the scripts of 181 `.vue` files 3 are lost, as in eess-ts 1.3.0. Markdown is read by the kernel's own mask of Markdown. Set against a CommonMark parse of 4,381 Markdown files with 155,110 marks, eess-ts 1.3.0 lost 8,376 and read 1,348 that are none, in 309 files; the kernel alone loses 354 and reads 14, in 12 files. What the kernel misreads in Markdown is [bug 0291](../0291-the-markdown-masker-honours-a-directive-inside-code.md)'s subject.

**A law holds it,** which would have found this record's texts and the three before it: of a text TypeScript reads without a fault, the mask leaves each `//` comment of the parser's as it is written, and beside the parser's comments no quote, no backtick and no slash. So nothing is left that the kernel could guess at. It is asked of the literals of the parse, and of those of the reading of what does not parse, over every source of the recorded cases and of this repository: 5,299 texts and 25,639 comments, in 1.5 seconds.

A rule built on the kernel alone, with no dialect to blank the literals, has only the kernel's guess. That is [bug 1201](../1201-a-rule-built-on-the-kernel-alone-misreads-the-waivers-of-a-file-with-jsx.md).

## Verification

- [x] Red first, on eess-ts 1.3.0. Through `eess-ts check`: `packages/ts/tests/cli/a-region-ends-where-it-is-written.test.ts`, the text above (exit 0) and a waiver of one line in the hole of a `className` and below a template type (exit 1). In the engine: three tests in `native/crates/eess-ts-native/src/reader/tests.rs`, each text of code also with a parse error behind it.
- [x] The law: `the_mask_leaves_the_line_comments_and_nothing_to_guess_at` in `native/crates/eess-ts-native/src/reader/tsx_mask/tests.rs`.
- [x] The mended reader over the same 1,984 files, with a waiver at the end of every line, in the four variants that have them: of 223,097 to 232,364 waivers none lost, and none read that stands in no comment.
- [x] Thirteen sabotage rows for what eess-ts blanks, eight of them new, each broken in place and red.
- [x] The engine of eess-ts and the seam with their recorded cases: 721 tests passed, and one failed for the one answer of `parseExclusionComments` that moved. That is decided under this record, and the test passes, in `native/conformance/cases/functions/eess-ts/decided.json`: a mutated file with a waiver on its line `#!/usr/bin/env node`, which stock read. Its other four lines are read as before.
- [x] One unit test of the mask said the old rule, that a template is one literal with its holes. It says the new one, and still names every other literal it named.
- [x] What holds the waivers of Markdown, each by itself: `scripts/nonvacuity/bad-applyfilters-parity.mjs`, with its eleven texts, and the six other fixtures that touch waivers.

Deferred: none
