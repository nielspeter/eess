# Bug 1164: a JavaScript file with JSX or types in it is passed over whole by every rule

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-files-passed-over`: JavaScript is read with JSX, and with types where that is needed, as TypeScript reads it.
- **Severity:** High. **A false green, in released code** (1.0.0 to 1.1.0): a React project that writes its pages in `.js` files was green whatever was in them.
- **Origin:** self-found · the measurement for [bug 1163](./1163-a-file-with-a-syntax-error-is-passed-over-whole-and-nothing-says-so.md): which files the engine's parser gives up on and TypeScript's does not, 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`src/page.js`:

```jsx
import { helper } from 'library'
export default function Page(props) {
  eval('1')
  return <main>{helper(props)}</main>
}
```

| rule                                             | 0.16.0       | 1.0.0 to 1.1.0              |
| ------------------------------------------------ | ------------ | --------------------------- |
| `modules(p).should().notContain(call('eval'))`   | red          | **`✓ … 0 failing`**, exit 0 |
| `modules(p).should().notImportFrom('library')`   | red          | **passes**                  |
| `functions(p)`                                   | holds `Page` | **holds nothing**           |
| `slices(p)…beFreeOfCycles()`, a cycle through it | red          | **passes**                  |

The same for `.mjs` and `.cjs`. A `.jsx` file was judged. `comment()` found the file's comments, so a project with that rule alone looked well.

The same for types in a JavaScript file: `function Page(props: Props)`, `import type`, a type alias, Flow's `?string`: 18 of 70 forms tried. TypeScript's parser reads them (its checker is
who complains), so 0.16.0 judged such a file.

Of the 18,075 JavaScript files installed with this repository and with React, Next and Node's types 7 hold JSX: packages publish what a build has taken it out of. A project's own files are where it is.

## Root cause

The engine asked its parser (oxc) for plain JavaScript in a `.js` file, where TypeScript reads JSX in every JavaScript file. The parser gave up at the first tag, handed back
a program with nothing in it, and set a flag, `fatal_error`, that no reader of the file looked at. An empty program says of a file what an empty file says.

It was known in three places and mended in each alone: a JSON file (finding 5755), the reader of a rule file, and the elements handed to `collectJsxElements()`.

## Fix

- **The setting**: `source_type` (`native/crates/eess-ts-native/src/reader/json.rs`) gives JavaScript JSX, whatever the extension. The 18,075 installed files read with it and without, whole trees compared: 7 are read that were not, none is read otherwise, none is lost.
- **Types**: a JavaScript file the parser still gives up on is read with types too. Second and not first, because `f<A>(b)` is a call with types and two comparisons without, which is how TypeScript reads it in JavaScript. A file that needs types and holds such a call is given up on.
- **The flag**: `reader::json::parse` answers a program or why the parser gave up, so no reader can take the one for the other. `oxc_parser::Parser` is a type clippy refuses everywhere else in the crate; four uses say why they may. What a project's file is given up on means is [bug 1163](./1163-a-file-with-a-syntax-error-is-passed-over-whole-and-nothing-says-so.md).

A function of one's own was refused by name at such a file (`the file does not parse`), and is handed it now as ts-morph would hand it. A type of Flow's own (`?string`) still refuses there, by its name: the view does not rebuild it.

`jsxElements()` holds the elements of `.jsx` and `.tsx` files alone, as its page says and 0.16.0 did.

**Of the 70 forms of JavaScript**, each after a call a rule forbids: 56 are judged, the call found. 14 refuse the project by name, none is silent. Two of them, a `#!` line that is not the first and `<!--`, were read in part until [bug 1163](./1163-a-file-with-a-syntax-error-is-passed-over-whole-and-nothing-says-so.md) and [bug 1169](./1169-code-after-an-html-comment-mark-is-passed-over.md) refused them. Of the twelve others TypeScript's parser refuses eight as well: `<T>(b) => b` and `<T>b`, five of
Flow's own (`{| |}`, `import typeof`, `opaque type`, a cast, `+b`), and a broken regular expression. Four it reads and its checker refuses, as every JavaScript engine does: `a() = 1`, `a()++`, a rest parameter that is not last, `a?.b = 1`.

**Flow.** What Flow and TypeScript write alike is read: annotations, `?string`, `import type`, `import { type A }`, the template a React Native project starts from. Flow's own is not, and refuses the project by name where 0.16.0 judged the file: `{| |}`, `{ ...A }` and `+a` in a type, a cast, `import typeof`, `opaque type`, `<T: Object>`, `Array<*>`, `component`, and
`useState<?string>(null)`. Such a project leaves those files out with `exclude`; the changeset and `docs/core-concepts.md` say so.

**One answer is not 0.16.0's, on purpose**: `a </x>/.exec('x')` in a JavaScript file. It is legal, a comparison with what a regular expression finds, and Node runs it. TypeScript reads `</` as the end of an element there, has three errors and loses the call; the engine finds it, as TypeScript does in a `.ts` file. None of the 13,049 JavaScript files installed with this repository holds the form.
It is the first entry under `decided` in `native/conformance/replay/ts-findings.files.json`.

**`--watch` saw TypeScript files alone** (`TS_FILE_RE`, `packages/ts/src/cli/watch.ts`), so an edit of a JavaScript file left the last answer on the screen. It runs again now.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-javascript-file-is-read-as-typescript-reads-it.test.ts`: calls, functions, imports, a cycle and a function of one's own, over `.js`, `.mjs`, `.cjs`, a `.js` file with types and a `.jsx` file; the first four red on the engine before.
- [x] The seven installed files compared with 0.16.0 by `native/conformance/replay/ts-findings.mjs`: of its 116 findings and 114 identities the engine before had 3 and none, and this one all.
- [x] 400 pages of real projects, their types taken out by TypeScript and named `.js`: all 35,284 findings and 35,276 identities are 0.16.0's, and the view of each is ts-morph's, node by node (616,668 nodes, `ts-files.mjs`).
- [x] `jsxElement()`, `call()`, `newExpr()`, `access()`, `comment()` and `jsxElements()` over functions, classes and modules, in `.js`, `.mjs`, `.cjs`, `.jsx` and `.tsx`: as 0.16.0 answers.
- [x] 23 kinds of JSON file, broken ones among them, as 0.16.0 answers: none is refused.
- [x] `--watch` on `.js`, `.jsx`, `.mjs` and `.cjs`: `packages/ts/tests/cli/watch.test.ts`.
- [x] The setting and its second try in `a_javascript_file_is_read_with_jsx_and_with_types_where_it_needs_them`.

Deferred: none
