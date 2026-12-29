# Bug 1171: a waiver in the braces of JSX is not read, and nothing says so

## Status

- **State:** Fixed — 2026-12-29, on `a-waiver-in-jsx-braces`: a block comment that is all its braces hold and begins with a directive is one, in a file that may hold JSX.
- **Severity:** Medium: it fails closed, the finding stays red. But no other waiver of one line works between two tags, and an author is told nothing.
- **Origin:** self-found · the merge of eess-ts 1.2.0 into the branch of [bug 1124](../1124-a-stale-exclusion-never-fails-a-rule-even-one-that-declares-all-excluded.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

```tsx
<main>
  {/* eess-exclude x/no-button: the print dialog needs one */}
  <button onClick={print}>Print</button>
</main>
```

The rule `x/no-button` stays red on the button, and no word is said of the waiver. `{/* … */}` is the one comment JSX has between two tags.

Asked of the released 0.16.0 and 1.2.0, in a `.tsx`, a `.jsx` and a `.js` file, with a rule on the element and one on a call in it. The two releases read each form alike. "Waives" is 1.2.0's answer: 0.16.0 puts the finding of the call on the function's line, so a waiver beside the call covers nothing there.

| the waiver                                                            | 1.2.0                                                                 | now                        |
| --------------------------------------------------------------------- | --------------------------------------------------------------------- | -------------------------- |
| `{/* … */}` before an element, between two, behind `</p>`             | **not read, in silence**                                              | waives                     |
| the same over several lines, or as a region                           | **not read, in silence**                                              | waives                     |
| `{`, `// …`, `}` on three lines                                       | read; it covers the `}`, and eess says it covers "only the NEXT line" | the same                   |
| the same as a region, `// …-start` to `// …-end`, each in braces      | waives                                                                | the same                   |
| `// …` between two tags                                               | text on the page, not read                                            | the same                   |
| `// …` before an attribute, or before the first tag behind `return (` | waives                                                                | the same                   |
| `/* … */` before an attribute, before the first tag, in plain code    | not read, in silence                                                  | the same: `//` works there |

So the one way there was took six lines for one element. And nothing told an author of it: every remedy eess prints writes `// eess-exclude …`, which between two tags is text on the page, and no page of the docs spoke of JSX.

## Root cause

Both masks blank every block comment before the kernel's one parser looks for a directive, and the parser looks behind `//` alone: `mask_ts_literals` in `native/crates/eess-ts-native/src/reader.rs`, `mask_non_comment_spans` in `native/crates/eess-kernel-native/src/mask.rs`, `scan_lines` in `native/crates/eess-kernel-native/src/exclusion_comments.rs`.

That was decided, in [bug 0154](./0154-a-directive-inside-a-string-literal-suppresses-a-real-violation.md): a block comment that explains a directive must declare none. The same record then found that masking does not settle it for `//`, and that a directive must begin its comment. JSX, which has no `//` between two tags, was not thought of.

## Fix

The kernel reads a block comment that is all its braces hold and begins with a directive, in a file that may hold JSX: `.tsx`, and every JavaScript extension. It covers the line after the braces close. eess-ts leaves such a comment to the kernel. What is said of one is written in braces, so the remedy of a waiver with no reason can be followed.

Three things that follow from it:

- **An empty block in such a file** (`catch {/* eess-exclude … */}`) is read too. Its text is a waiver, written as one.
- **The slash of a tag** was taken for the start of a regular expression, which hid a comment behind `</p>`. It hid a `//` waiver as well: [bug 1174](./1174-a-waiver-behind-a-jsx-tag-on-its-line-is-lost.md), mended with this.
- **A glob in a `//` comment above** hid one, as it hid every waiver, and with regions in braces it made a red run green: [bug 1175](./1175-a-glob-in-a-line-comment-hides-the-waivers-below-it.md), mended with this.
- **The kernel's own mask,** which a rule built on the kernel alone meets, knows no attribute's text and no text of the page. It reads such a waiver in an attribute's text over two lines, and in a string behind an apostrophe on the page. A `//` waiver is misread there too. Through eess-ts both are text.

[ADR-012](../../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md) has it as its property 2 applied, with a row.

**Not changed: any other block comment.** Reading them all would undo [bug 0154](./0154-a-directive-inside-a-string-literal-suppresses-a-real-violation.md)'s decision and the recorded answers that hold it, and `//` can be written wherever one stands. That a `/* eess-exclude … */` is passed over without a word stays so; the docs say it now.

**Beside it, in the docs:** the first waiver both pages show stood above a method. Since 1.0 a finding is on the line at fault, so that waiver covered nothing and the rule was red. It stands above the line now.

## Verification

- [x] Red test first, through `eess-ts check`: `packages/ts/tests/cli/a-waiver-in-jsx-braces.test.ts`, run against the released 1.2.0: the four on what is read were red, and the three on what is not were green, as they are now.
- [x] What must not be read is not: a comment that speaks of a waiver, text on the page, a string, a template, a commented-out line, a block comment beside code in its braces, and the form in a `.ts`, `.vue`, `.svelte` or `.md` file.
- [x] The engines' tests of the three crates that changed or read waivers (kernel, TypeScript, seam), the recorded cases of stock eess 8595143 among them: 1,112 passed, none failed, no recorded or decided answer moved. A first run without the stock copy linked was red in five of its answers; with the link they are green. Beside them 14 test files of eess-ts, 91 tests.
- [x] Thirteen sabotage rows, seven new and six written anew, each broken in place: twelve turned a test red, and one, "a comment that explains one read", turned none, for the parser refuses such a comment too. The guard has its own test in `native/crates/eess-kernel-native/src/mask.rs` now, and the row is red.
- [x] eess-ts asks whether a comment is alone in its braces of the text as written, not of the one with its literals blanked, where `{'a' /* eess-exclude … */}` looks so. The review found that nothing held it: a test in `native/crates/eess-ts-native/src/reader/tests.rs` and a row do.

Deferred: none
