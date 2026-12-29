# Bug 1176: eess-ts looks for comments its parser has already found

## Status

- **State:** Draft. Not built. The three misreadings below are mended, each where it stood.
- **Severity:** High: the first text below is a false green through eess-ts, in released code and today. Not known to be met as a region; a comment in such a place is ordinary. The three mended were found in one day, and two of them were false greens as well.
- **Origin:** self-found · [bug 1171](./fixed/1171-a-waiver-in-the-braces-of-jsx-is-not-read.md), [bug 1174](./fixed/1174-a-waiver-behind-a-jsx-tag-on-its-line-is-lost.md) and [bug 1175](./fixed/1175-a-glob-in-a-line-comment-hides-the-waivers-below-it.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

A waiver is read out of a file in three steps: eess-ts blanks the literals of its parse, then the block comments by a search for `/*`, and the kernel looks through the rest for `//`, stepping over what it takes for a string or a regular expression. The last two guess at what the parser has decided. Where a guess hides the end of one region and the start of the next, two regions become one, and a finding between them is waived by nobody's word.

**Through eess-ts, still misread** (found by the review of the three, on the released code as on the mended):

- **A mark inside a template's `${ … }` is hidden**, since the whole template is blanked, its holes too. Two hidden marks join two regions, and this exits 0 over a `bad(2)` nobody waived:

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

  A waiver of one line in such a hole does nothing, and its finding stays. With a waiver put at the end of each line of 2,406 real files, all 312 that eess-ts loses are of this kind, a `className` over several lines for the most.

- **A template type with a hole is not blanked**: below ``type R = `/api/${string}/*` `` every waiver of the file was lost, and its findings stay.

**In a file that is not code** eess-ts looks for TypeScript's literals and for `/*` too, where neither means anything. The kernel reads each of these rightly alone (found by the last review of the three, over 10,086 such files, on the released code as on the mended):

- a bare glob (`src/*.ts`) in one region of a Markdown page, with a `*/` further down, joins the region to the next;
- a waiver between that glob and that `*/`, or behind an apostrophe on its line, is lost;
- an example of a waiver in a code block is read as a waiver;
- two ids with slashes in one waiver (`a/b, c/d-e`) are read as one, for `/b, c/d` looks like a regular expression.

**The kernel reading a file alone** (a rule built on the kernel, with no dialect to blank the literals) has only its guess, and this record does not change that. Measured there, in a `.tsx` file: a waiver is lost behind an apostrophe on the page (`don't`), behind a link written on the page (`http://…`), behind `/* … */ />` and behind `< /i>` written with a space; and two are read that are none: one that stands in an attribute's text over two lines, and `// eess-exclude …` as text on the page, behind a tag or behind other text. Each of the lost ones can hide a region's mark as well.

## Not the way

An error at a `-start` met inside an open region of the same rule. In each text of the three records the second `-start` was hidden with the first `-end`, so it would have been met by nothing. Where the `-end` alone is hidden, the run is red today.

## Fix

- [ ] Hand the kernel a file that is not code with no mask of eess-ts's, if no recorded answer moves by it.
- [ ] Decide whether eess-ts lends the kernel its comments, each with its line, as eess-py does ([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md), "A comment the kernel cannot lex, lent by its dialect"): then no mask decides what a comment is. Two things to settle first. A file whose parse has an error is read by TypeScript's recovery, of which eess-ts keeps the literals and no comments. And stock's recorded answers were made with the masks.
