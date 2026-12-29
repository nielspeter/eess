# Bug 1176: eess-ts looks for comments its parser has already found

## Status

- **State:** Draft. Not built. The three misreadings below are mended, each where it stood.
- **Severity:** Medium: a cause, with no text known to be misread through eess-ts today. Its last three were found in one day, and two of them were false greens in released code.
- **Origin:** self-found · [bug 1171](./fixed/1171-a-waiver-in-the-braces-of-jsx-is-not-read.md), [bug 1174](./fixed/1174-a-waiver-behind-a-jsx-tag-on-its-line-is-lost.md) and [bug 1175](./fixed/1175-a-glob-in-a-line-comment-hides-the-waivers-below-it.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

A waiver is read out of a file in three steps: eess-ts blanks the literals of its parse, then the block comments by a search for `/*`, and the kernel looks through the rest for `//`, stepping over what it takes for a string or a regular expression. The last two guess at what the parser has decided. Where a guess hides the end of one region and the start of the next, two regions become one, and a finding between them is waived by nobody's word.

**The kernel reading a file alone** (a rule built on the kernel, with no dialect to blank the literals) has only its guess, and this record does not change that. Measured there, in a `.tsx` file: a waiver is lost behind an apostrophe on the page (`don't`), behind a link written on the page (`http://…`), behind `/* … */ />` and behind `< /i>` written with a space; and one that stands in an attribute's text over two lines is read. Each of the lost ones can hide a region's mark as well.

## Not the way

An error at a `-start` met inside an open region of the same rule. In each text of the three records the second `-start` was hidden with the first `-end`, so it would have been met by nothing. Where the `-end` alone is hidden, the run is red today.

## Fix

- [ ] Decide whether eess-ts lends the kernel its comments, each with its line, as eess-py does ([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md), "A comment the kernel cannot lex, lent by its dialect"): then no mask decides what a comment is. Two things to settle first. A file whose parse has an error is read by TypeScript's recovery, of which eess-ts keeps the literals and no comments. And stock's recorded answers were made with the masks.
