# Bug 1134: eight type files that most projects have are still refused, and five JSDoc forms are placed otherwise than TypeScript places them

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-refused-comment-forms`: every one of the 1,866 files but `lib.dom.d.ts` is viewed as ts-morph reads it, and each form below is a recorded case.
- **Severity:** High, for the first form of the first table and by the measure of [bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md): a rule whose own function follows every import is still refused in a project that imports `next` or `next/server`, though the rule and the code are right, and 0.16.0, which read ts-morph's own tree, judged such rules. It fails closed: nothing passes by it. The other two forms were met by no walk over imports, and the second table's answer a wrong span or name to a function that reads a comment's nodes, which no rule of eess's own does: Medium and Low by themselves.
- **Origin:** self-found · the fix of [bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md), which looked once over the type files nearly every project has, 2026-12-28
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-29

## Symptom

With [bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md) fixed, the native view of 1,866
type files was asked for once: `@types/react` 19.3.0 (13 files), `@types/react-dom` 19.3.0 (14), `@types/node` 24.19.5
(72), TypeScript 5.9.3's own `lib` (102) and `next` 16.5.3 (1,665). Eight are refused, by three forms:

| the form                                                                                   | refused as                                                                        | the files                                                                                                   |
| ------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| a backtick after a name: ``{@link KeyObject `KeyObject`}``, ``@param [url] `HTTP` status`` | a JSDoc name followed by what TypeScript's scanner reads as a comment or a string | `@types/node`'s `crypto.d.ts`, `module.d.ts` and `perf_hooks.d.ts`; `next/dist/server/api-utils/index.d.ts` |
| an accessor in an interface: `interface A { get a(): string }`                             | an accessor signature                                                             | `lib.dom.d.ts`, `lib.es2024.arraybuffer.d.ts`, `lib.es2024.sharedmemory.d.ts`                               |
| a name in braces after `@see`: `@see {visitNode}`                                          | a braced JSDoc @see name inside a body                                            | `typescript.d.ts`                                                                                           |

**The first is met by an ordinary walk.** Over a project with one file that imports from `next`, `next/server`,
`next/headers`, `next/navigation` and `next/image`, a predicate that follows every import and re-export was refused after 21
files, at `next/dist/server/api-utils/index.d.ts`. It is the only file of `next`'s 1,665 that is refused. The walk of a
project that imports `react`, `react-dom` and `next/link` is judged. The three files of `@types/node` are reached by no
import of `node:crypto` (`getModuleSpecifierSourceFile()` answers nothing for a module declared by name), and TypeScript's
`lib` files by no import at all.

The second is no JSDoc form, and is refused in a project's own file too.

**Read otherwise, with no refusal.** Of 19 neighbour forms compared with ts-morph's own answers, these differ, as they did
before that fix. Each places a node of the comment, or names it, otherwise:

| the comment                    | ts-morph                                                 | the native view                      |
| ------------------------------ | -------------------------------------------------------- | ------------------------------------ |
| `@see class`, `@see this.name` | a reserved word is no name: a missing one, then the text | the word is the name                 |
| `{@link Foo#default}`          | the member's name is missing                             | the member's name is `default`       |
| `@param label.text[]`          | the name runs to after the `[]`, which are its tokens    | the name ends before the `[]`        |
| `{@link a} {@link b}`          | the text between starts where the second link does       | it starts right after the first link |
| `@extends Base {@link other}`  | the same                                                 | the same                             |

One more, met by review: the last part of `@see name.More` with a no-break space before `More` reads ` More`, the space with
it, where ts-morph reads `More`: the start of a node is looked for byte by byte, and that space is two.

Two more of the 19 are refused by name: `{@link Foo#bar.baz}` and `@see name.#own`.

**What a rule's own function saw wrong of each**, by a run of one that reads every node of the file: for `@see class` a name
where TypeScript has none; for `{@link Foo#default}` the member `default`, where it has none; for `@param label.text[]` a name
cut short; and for the text between two links its spaces as its text and, where the links stand on different lines, a wrong
line (`getStartLineNumber()` 2 where ts-morph says 4), which is where a finding about it would have opened. No rule of
eess's own reads any of them.

**Three more were met on the way**, each by comparing what had been judged with ts-morph and not by a refusal:

| the form                                                                                                        | ts-morph                                    | the native view                                      |
| --------------------------------------------------------------------------------------------------------------- | ------------------------------------------- | ---------------------------------------------------- |
| a comment on a line of its own before a named member of a tuple (on the member's line TypeScript attaches none) | the member holds the comment                | **no comment, and nothing said**, in two of `next`'s |
| a member of a parameter: `@param {Object} opts`, then `@param [opts.flip]`                                      | the member's tag ends where its text does   | it ran over the line break after it                  |
| a template's default: `@template [T = string]`                                                                  | each part's `getPos()` is before its spaces | after them                                           |

## Reproduction

The forms of the tables, each in a file of its own, recorded by
`node native/conformance/record/ts-view.mjs --out <cases.json> <folder>` (the oracle is ts-morph) and compared by
`EESS_VIEW_CASES=<cases.json> cargo test -p eess-ts-native --test view_cases -- --nocapture`, which prints each refusal and
each difference.

## Root cause

One for most of them. Where TypeScript's JSDoc parser asks its ordinary scanner for a token, the port
(`native/crates/eess-ts-native/src/ts_kinds/jsdoc.rs`) read one by hand: the JSDoc scanner's, corrected for spaces and hyphens,
and refused where that would not do (a quote, a brace, a `#`). The accessor and the tuple's comment were forms the walk of a type
did not have (`native/crates/eess-ts-native/src/ts_kinds.rs`).

## Fix

- **The ordinary scanner is TypeScript's own port, which was there.** The crate already holds a mirror of that scanner, for the
  literals of a file with syntax errors (`native/crates/eess-ts-native/src/reader/tsx_mask/scanner.rs`). The JSDoc parser asks it
  now (`ordinary_token`), so a template, a string, `...`, `.5` and `#name` are the tokens TypeScript reads, and the parser
  follows TypeScript's own functions name for name (`parseIdentifier`, `parseRightSideOfDot`, `parseJSDocNameReference`,
  `parseJSDocLinkName`). The forms of both tables follow from it, but for the text between links, whose start is looked for past
  its end and by character.
- **An accessor in an interface** is a class's accessor with no body, as TypeScript parses it.
- **A named member of a tuple** is asked for its comment, as every other member is.
- **A comment right after a name or between its parts** (`@see a // b`) stays refused, by its name: none was met.

- **eess's own rule over function bodies**, `smells.duplicateBodies()`, was refused for the same forms inside a body, which nobody
  had looked at: [bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md) and its
  changeset said no built-in rule was. It is judged now. Where a body still is not read, its refusal has the remedy
  [bug 1133](./1133-a-refusal-for-a-file-eess-cannot-read-tells-the-author-to-fix-the-rule.md) gave the others, in place of "Fix
  the call to …".

- **What a baseline knows a finding by.** With no walk of its file, a finding of eess's own `property()`, `expression()` or `comment()`
  matcher had no identity, and a baseline knew it by its message. A file with one of these forms has a walk now, and its
  findings the identity every other file's have: a baseline of 0.16.0 matches there again (3 of 3 entries, where 1.0.7
  matched none), and one that 1.0.0 to 1.0.7 wrote reports those findings once more. The changeset names who is affected.

**What stays refused.** `lib.dom.d.ts`: with its accessors read, four comments of it say "the @import at-rule" in prose, which
TypeScript reads as an import tag. That tag and three others refuse whole files of ordinary JavaScript:
[bug 1140](../1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md).

## What moved, of every comment that was at hand

By `native/conformance/replay/ts-comments.mjs`, over 65,186 different comments of 27,519 installed source files, between
[bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md)'s fix and this one:

| the comments               | number |
| -------------------------- | ------ |
| judged before, refused now | 0      |
| refused before, judged now | 16     |
| judged otherwise           | 10     |
| refused before and after   | 907    |

The 26 that moved answer as ts-morph does. So do all 64,279 that are judged, compared once with ts-morph's own
answers (1.7 million nodes), but one: a union written with a leading `|` over several lines in `@param {...( | A | B )}`, whose list
starts at the line's `*` in ts-morph's tree and after it in the view. It was so before, and is noted in
[bug 1140](../1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md).

## Verification

- [x] Red test written first, through the public door: a rule whose own predicate walks an import into a file with each of the forms is judged, and reads its nodes, positions, lines and texts as ts-morph does (`packages/ts/tests/a-file-of-types-is-read-whole.test.ts`: fifteen forms, all red on [bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md)'s engine).
- [x] The goal, as a test over the installed files: every `.d.ts` of TypeScript and `@types/node` is viewed as ts-morph reads it, but for the one named (`packages/ts/tests/the-types-every-project-has.test.ts`, in CI). Run once over all five packages with `EESS_TYPES_ROOT`: 1,866 files, green; on [bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md)'s engine red.
- [x] The walk over `next`'s types above, over every import and re-export: judged, through 285 files, 276 of them `next`'s, and it finds the server module planted behind a browser component. ts-morph 28 reads the forms and TypeScript's files as 27 does.
- [x] `smells.duplicateBodies()` over a body with four of the forms is judged (the same file; red on the engine before both fixes), and refused over a body it cannot read it says what is true (`packages/ts/tests/cli/a-rule-refused-for-a-file-eess-cannot-read.test.ts`, red before).
- [x] A finding has one identity whatever comment stands in its file (`packages/ts/tests/a-file-of-types-is-read-whole.test.ts`, red on the engine before).
- [x] Recorded cases for each form, by ts-morph: 11 files, 3,923 nodes (`native/conformance/cases/ts-view/comment-forms.json`); the 221 files that were there are unmoved.

Deferred: [bug 1140](../1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md), the
tags that still refuse a file.
