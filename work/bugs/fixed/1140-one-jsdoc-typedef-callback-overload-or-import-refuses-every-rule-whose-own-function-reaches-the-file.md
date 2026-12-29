# Bug 1140: one `@typedef`, `@callback`, `@overload` or `@import` in a file refuses every rule whose own function reaches it

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-jsdoc-type-tags`: the comments are read, as TypeScript reads them, in five steps and one release. Ten of the 65,186 different JSDoc comments installed here are still refused, by name (below).
- **Severity:** High. **The first run of a JavaScript project that writes its types in comments breaks**: `@typedef` and `@import` are how such a project says its types, and the first rule of its own that walks an import into one of those files, or searches it with a matcher of its own, is refused, over code that is ordinary and a rule that is right. 0.16.0 judged every one of them. It fails closed: nothing passes by a refusal. (With it goes a false pass, [bug 1148](../1148-a-file-is-two-objects-to-a-rules-own-function-where-eess-builds-no-view-of-one.md): a file whose comment eess does not read is what makes another file two objects to a rule, so that bug shrinks with each step below, and is gone from a project whose every file is read.) A project of TypeScript alone meets it seldom.
- **Origin:** self-found · the fix of [bug 1134](./1134-eight-type-files-most-projects-have-are-still-refused-and-five-jsdoc-forms-are-placed-otherwise.md), which asked every installed JSDoc comment of the engine, 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

```js
/**
 * @typedef {Object} Shape
 * @property {string} name
 */
/** @param {Shape} shape */
export function area(shape) {
  return String(shape.name)
}
```

```
eess-native declined rule "…" (rule-kind-not-ported): the native view of …/shapes.js is not built: a JSDoc @typedef tag inside a body
```

A project of five such files, one for each tag and one with none, each imported by another file (`allowJs`), and one rule
of each kind over each. The four tags answer alike (the rule over bodies was asked of `@typedef`):

| the rule                                                              | 0.16.0 | 1.0.7 and 1.1.0 | 1.1.0, with no ts-morph installed |
| --------------------------------------------------------------------- | ------ | --------------- | --------------------------------- |
| eess's own `notContain(call('eval'))` and `notImportFrom(…)`          | judged | judged          | judged                            |
| eess's own `smells.duplicateBodies()`, a tag inside a function's body | judged | **refused**     | **refused**                       |
| a predicate that reads the text of the file it is handed              | judged | judged          | **refused**                       |
| a predicate that reads the comment's own nodes in that file           | judged | judged          | **refused**                       |
| a predicate that walks an import into the file, and reads nothing     | judged | **refused**     | **refused**                       |
| a predicate that walks an import into it and reads its functions      | judged | **refused**     | **refused**                       |
| a matcher written by hand, over the calls of the file                 | judged | **refused**     | **refused**                       |

All of it is judged on this tree, and a rule finds what it is written to find.

**And a baseline.** In such a file a finding of eess's own `property()`, `expression()` or `comment()` matcher has no identity, since the
engine names it off the walk it does not have, and a baseline knows it by its message: one written by 0.16.0 matches none
there. The day the file is read, a baseline written meanwhile reports those findings once more, as it did for
[bug 1134](./1134-eight-type-files-most-projects-have-are-still-refused-and-five-jsdoc-forms-are-placed-otherwise.md)'s forms.

The two that are judged only with ts-morph are handed ts-morph's own tree of the file, which eess-ts makes for a file it
builds no view of. A file that is reached, and not handed, has no such way.

**How common.** Of the 27,519 source files installed with this repository and with React, Next and Node's types, 10,487 hold a
JSDoc comment, and 509 hold one the engine refuses: 419 of the 6,181 JavaScript files that have any, 86 of 4,075
declaration files and 4 of 231 other TypeScript files. By form, in files:

| the form                                             | files           |
| ---------------------------------------------------- | --------------- |
| `@typedef`                                           | 246             |
| `@import`                                            | 231             |
| a type the engine does not read                      | 51              |
| `@overload`                                          | 34              |
| `@callback`                                          | 32              |
| `@type` with no braces                               | 26              |
| nine others, such as `@see` or `@param` with no name | 8 at most, each |

Among them is `lib.dom.d.ts`, TypeScript's own, by four comments that say "the @import at-rule" in prose. TypeScript reads
that as an import tag and the words after it as an expression, with nodes that end before they start. No import leads to
that file; a function that asks the checker for a DOM declaration does.

## Reproduction

In a new, empty folder:

```bash
mkdir src
cat > src/shapes.js <<'JS'
/**
 * @typedef {Object} Shape
 * @property {string} name
 */
/** @param {Shape} shape */
export function area(shape) { return String(shape.name) }
JS
printf "import { area } from './shapes.js'\nexport const own = area\n" > src/uses.js
printf '{ "compilerOptions": { "allowJs": true, "module": "esnext", "moduleResolution": "bundler", "noEmit": true }, "include": ["src"] }\n' > tsconfig.json
printf '{ "name": "typedef", "private": true, "type": "module" }\n' > package.json
npm install --silent --no-audit --no-fund @nielspeter/eess-ts@1.0.7 ts-morph@28 typescript@5
cat > walk.rules.mjs <<'RULES'
import { definePredicate, modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
const importsAFile = definePredicate('import a file of the project', (f) =>
  f.getImportDeclarations().some((d) => d.getModuleSpecifierSourceFile() !== undefined))
export default [
  modules(p).that().satisfy(importsAFile).should().notImportFrom('**/nowhere/**').rule({ id: 'walk/typedef', because: 'x' }),
]
RULES
npx eess-ts check walk.rules.mjs
```

The counts: `native/conformance/replay/ts-comments.mjs`, whose head says how.

One comment of the 64,279 that are judged is read otherwise than ts-morph reads it: a union with a leading `|` over several
lines in `@param {...( | A | B )}`, whose list starts at the line's `*` there and after it in the view.

That one is read as ts-morph reads it since step 2: a list starts where its first member does, and only a comment node of
ts-morph's own makes an exception.

## Root cause

A view of a file is built whole or not at all (`file_view`, `native/crates/eess-ts-native/src/host_view.rs`), and the port of
TypeScript's JSDoc parser (`native/crates/eess-ts-native/src/ts_kinds/jsdoc.rs`) refuses these tags by name. So one comment the
port does not read takes the whole file with it, for a function that never looks at a comment.

## Fix

Decided 2026-12-29, under the owner's delegation: **the comments are read, as TypeScript reads them**, in five steps and one
release. The other way, a view with the unread comment left out and a refusal where a function asks for it, is not built (below).

Each step adds to those above it. "Packages" are the 84 whose JavaScript holds a refused comment, counted when none is left.

| step | what is read                                                             | `.js` files read, of 419 | packages |
| ---- | ------------------------------------------------------------------------ | ------------------------ | -------- |
| 1    | `@import`                                                                | 143 (34.1%)              | 11       |
| 2    | `@typedef`                                                               | 295 (70.4%)              | 30       |
| 3    | every type                                                               | 338 (80.7%)              | 44       |
| 4    | `@callback` and `@overload`                                              | 382 (91.2%)              | 65       |
| 5    | `@type`, `@this`, `@enum` with no braces, and a tag with a piece missing | **412 (98.3%)**          | 80       |

- **The types** (`native/crates/eess-ts-native/src/reader/tsx_mask/jsdoc_types.rs`) are read by the crate's mirror of TypeScript's own
  parser, which had every rule of it but made no nodes; it writes them down now. It replaces the reading there was, a parse
  by oxc with JSDoc's forms cut out by hand at the top of a type, and gave the same answer for every comment that had one.
- **The tags that hold tags** are `native/crates/eess-ts-native/src/ts_kinds/jsdoc/type_tags.rs`, `@import` is `import_tag.rs` beside it.
- A node of a comment has its parent from the reader and not from its place: a `@callback`'s signature starts where the tag does,
  and a missing name has no width.
- The view answers as ts-morph where these nodes are new to it: `isTypeOnly()` of a comment's import clause is `true`, and
  `getName()` of a specifier named by a string is that text, in an ordinary import too.

**One release for all five.** A file that becomes readable gives its findings of `property()`, `expression()` and `comment()`
another identity, as [bug 1134](./1134-eight-type-files-most-projects-have-are-still-refused-and-five-jsdoc-forms-are-placed-otherwise.md) did.
Asked with one file for each tag: a baseline of 1.0.7 reports its `comment()` and `expression()` findings once more, one of 0.16.0
is matched whole.

### What it was held against

Each step, and the whole of it, against ts-morph's own tree, node by node: kind, position, start, end, parent and every accessor.

- **Every installed comment**: 65,186 different ones. Judged before and refused now: 0. Newly judged: 897. Judged otherwise: 466. All
  1,363 that moved are ts-morph's, 81,375 nodes. (Judged otherwise are the text of a string or a template in a comment, which was
  refused where a function asked, and the list of a union that starts with `|`.)
- **Comments made from JSDoc's grammar** (`ts-comments.mjs make`): each tag with each kind of type, name and trailing text, types nested in types. Three
  seeds of 20,000, 49,832 judged and each as ts-morph has it, 2.2 million nodes; what is refused of them is refused by name. 753 of them are a recorded
  case. **This was written after the five steps, and the first run found what the others could not**: a parameter of `function(…)`
  that is a function itself, or starts with `(` or `-`, ended the type there, in silence, where the engine before had it right. No
  installed comment holds one, and the damaged ones are made of those.
- **Whole files**, as they stand on disk: 1,999, among them each of the 499 with such a comment that is read now. 11.4 million nodes; two files
  differed, by [bug 1153](./1153-a-doc-comment-before-an-object-is-in-the-object-and-one-before-an-arrows-body-is-in-nothing.md), older than this and fixed beside it, as
  [1150](./1150-the-doc-comment-of-a-directive-stands-beside-its-statement.md), [1151](./1151-a-line-comment-that-ends-in-a-space-is-no-comment-of-the-node-after-it.md) and
  [1152](./1152-the-doc-comment-before-a-parenthesis-is-the-statements-too.md) had been.
- **Comments with an error in them.** The reader takes what TypeScript's parser recovers from, so a wrong walk would be silent there. Real
  comments with a character taken out, doubled or put in, most of them inside a type: the 21 that differed in the first 59,000 were ported, and then
  none of 89,000 did.

- **Time and memory** of a read, against the engine before the first step, both built as a pull request's library is, medians of five and of three: a
  rule with a function of its own over 560 TypeScript files, 901,889 nodes, 1.86 s of processor time against 1.87 s, 504 MB against 503 MB; 311 JavaScript
  files with 6,717 types in their comments, 0.36 s against 0.36 s.

### What stays refused, by name

Ten of the installed comments: six that say "the @import at-rule" in prose, four of them in `lib.dom.d.ts`, which TypeScript
reads as an import with an expression for its clause; one `@import` with no string after it; and three with a `//` comment inside a type.

By form, met or not: a comment inside a type; an expression inside one (a default, a computed name that is no `a.b`), a
decorator, a block; a string or template that nothing closes; tokens TypeScript passes over in a parameter list; an `@import` whose clause, module or attributes are no import's;
`@template [T]` with no default, or with its `[` not closed, or with a modifier (`const T`, `static T`); and a parameter's default that reads otherwise as JSX.

### The way not taken: the refusal moves from the file to the comment

The view would be built, the comment a `JSDoc` node with its place and text and its inside marked unread. **What it must not become
is a comment handed to a function with something missing and nothing said.** Every way a function can come to a comment, or
be changed by one:

| what is asked                                                               | comes to the inside?                         | it would                               |
| --------------------------------------------------------------------------- | -------------------------------------------- | -------------------------------------- |
| `getChildren()`, `getChildCount()` of the node that owns the comment        | no: they list the `JSDoc` node itself        | answer                                 |
| the same of the `JSDoc` node; `getDescendants()` of anything around it      | yes                                          | refuse                                 |
| `getDescendantsOfKind(k)`, `k` a node kind (`CallExpression`)               | no: ts-morph searches these without JSDoc    | answer                                 |
| the same, `k` a token or JSDoc kind (`Identifier`, `StringLiteral`)         | yes                                          | refuse                                 |
| `getFirstDescendantByKind(k)`, a token kind                                 | only if nothing stands before the comment    | answer if found before, else refuse    |
| `forEachDescendant()`                                                       | no: `forEachChild` skips JSDoc               | answer                                 |
| `getParent()`, `getAncestors()`, texts, positions, lines, roles             | no                                           | answer                                 |
| `getLeadingCommentRanges()`, `getTrailingCommentRanges()`                   | no: TypeScript's scan of the text            | answer                                 |
| `getScope()` of a class member in a `.js` file                              | yes: `@private` in the comment is its answer | refuse where its own comment is unread |
| types through the checker                                                   | no: TypeScript reads the comment itself      | answer                                 |
| a declaration the checker names (`Shape` of `@typedef`)                     | yes                                          | refuse                                 |
| `getImportStringLiterals()` in a `.js` file                                 | yes: it holds the specifier of `@import`     | refuse                                 |
| `getExportedDeclarations()` of a `.js` file, `getJsDocs()`, `getText(true)` | yes                                          | refused by name today, and still       |

Nine places in the engine ask for a file's tree and would each need the same answer. It would serve walks and matchers in all
509 files at once, for forms nobody has met yet, for 8 to 9 tasks. It is left out because it would refuse, until the comment
is read, what is judged today on ts-morph's own tree; because a reader added later is silently short unless it is guarded; and
because the five steps leave it 15 files. Whether to build it is asked again of what those steps leave.

## Verification

- [x] The decision, recorded with what was measured (above).
- [x] Red tests written first, through the public door: `packages/ts/tests/a-javascript-file-that-writes-its-types-in-comments-is-read.test.ts`. Nineteen forms, each by a predicate that walks an import into the file and reads its nodes as ts-morph has them, and by a condition and a matcher written by hand; each red on the engine before its step, and a function type of functions, red on the first head of this branch.
- [x] Every accessor of the new nodes against ts-morph's own answers: `native/conformance/cases/ts-view/type-tags.json`, 6,181 nodes, and `made-comments.json` beside it, 31,345.
- [x] What is refused is refused by its name: `a_jsdoc_tag_this_engine_does_not_read_is_declined_by_name` (`native/crates/eess-ts-native/tests/file_walk.rs`), 28 comments.
- [x] 404 of the 419 files, by the count above asked again: 412.
- [x] No installed comment that is judged today is refused or answered otherwise, unless ts-morph answers it so.
- [x] The table of the symptom, asked again with the same rules: all judged, `smells.duplicateBodies()` too.

Deferred: none
