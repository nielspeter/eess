# Bug 1169: code after `<!--`, or after `-->` at the start of a line, is passed over

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-files-passed-over`: a file in which the parser takes one of the two marks for a comment refuses its project by name, and the refusal says what to write.
- **Severity:** High. **A false green, in released code**, and in a TypeScript file over code that runs. Never met: none of 27,505 installed files holds the form as code.
- **Origin:** self-found · the views of 70 forms of JavaScript compared with ts-morph's for [bug 1164](./1164-a-javascript-file-with-jsx-is-passed-over-whole.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`src/a.ts`, a module:

```text
const r = n<!--a[eval('1')]
```

To TypeScript that is `n < !--a[eval('1')]`: it reports no parse error, writes it so to the JavaScript, and the call runs there. `modules(p).should().notContain(call('eval'))` is red on 0.16.0 and passed on 1.1.0 and on the tree before this fix.

Thirteen files were asked, each with the call behind the mark. 0.16.0 finds it in all.

| the file                                                 | 1.1.0           | before this fix                                                                                             | what runs it                                                                   |
| -------------------------------------------------------- | --------------- | ----------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| `.ts`, module: `<!--` on the line, or on its own line    | **passed over** | **passed over**                                                                                             | the call runs once compiled                                                    |
| `.ts`, script: `<!--` on its own line                    | **passed over** | **passed over**                                                                                             | the call runs once compiled; a comment to Node, which only takes the types out |
| `.js`, `.mjs`, `.jsx`, module: `<!--`                    | **passed over** | **passed over**                                                                                             | Node refuses the file (`.jsx` not asked)                                       |
| `.js`, `.cjs`, script: `<!--`, and `-->` in a `.js` file | **passed over** | **passed over**                                                                                             | a comment, as the language has it: nothing runs                                |
| `.js`, `.ts`, module: `-->` at the start of a line       | **passed over** | **passed over**                                                                                             | a syntax error                                                                 |
| `.mjs`: `-->` at the start of a line                     | **passed over** | refused by name ([bug 1163](./1163-a-file-with-a-syntax-error-is-passed-over-whole-and-nothing-says-so.md)) | a syntax error                                                                 |

A function of one's own is handed the file without that code too. `while (n --> 0)` on one line is read rightly, and prettier writes `n < !--a`, which is read rightly.

## Root cause

oxc reads the two marks as the comments a browser's script may hold (ECMAScript, Annex B.1.1) and drops the rest of the line. In a script it says nothing; in a module it reports an error and goes on, so
`fatal_error` is not set, and nobody reads the error (`read_left_angle` and `read_minus`, `lexer/punctuation.rs`, oxc_parser 0.160).

## Fix

The mark stands among the parser's comments by a kind of its own (`CommentKind::HtmlOpen`, `HtmlClose`), so a file that holds one is refused by name, as [bug 1163](./1163-a-file-with-a-syntax-error-is-passed-over-whole-and-nothing-says-so.md) refuses a file the parser gives up on (`native/crates/eess-ts-native/src/reader/json/whole.rs`):

```
src/a.ts:1: `<!--` begins a comment in a plain script and is code to TypeScript, so eess-ts cannot tell which it is. Write `//` before it if it is a comment, `< !--` if it is code
```

Of `-->` it says to write `//` before it, or to move `--` to the line above: TypeScript has an error there, and `-- >` is no way out of it, since no line break may stand before a postfix `--`.

A script and a module alike. In a script TypeScript judges the code and no engine runs it, so either answer would be wrong to someone, and which of the two a `.js` file is, eess is not told. What it says to write means one thing to everybody.

**What stays as it is**: 0.16.0 judged the code behind the mark, and this engine asks for it to be written otherwise. To read it as TypeScript does, the parser would need patching. Nobody has met the form: none of 27,505 installed files holds it as code.

And the parser's other errors after which it goes on: they were asked, one by one, and others did leave code out. [Bug 1163](./1163-a-file-with-a-syntax-error-is-passed-over-whole-and-nothing-says-so.md) holds them, and the rule that needs no list.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-file-read-in-part-refuses-its-project.test.ts`: both marks, in `.ts` and in `.js`, by their line and with what to write; and each way out it names, judged.
- [x] The files of the table, in seven extensions: refused by name, but for `<!--` behind code on one line in a `.mjs` or `.mts` file, which is a module to the parser: it is read as TypeScript reads it, the call found.
- [x] `while (n --> 0)` and `n < !--a` are read, and so is a mark in a string, a template, a regular expression and a comment (`native/conformance/replay/whole-files.forms.jsonl`).

Deferred: none
