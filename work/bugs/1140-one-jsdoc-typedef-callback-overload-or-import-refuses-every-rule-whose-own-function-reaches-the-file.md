# Bug 1140: one `@typedef`, `@callback`, `@overload` or `@import` in a file refuses every rule whose own function reaches it

## Status

- **State:** Draft, decided. The way is chosen (below: the comments are read, in five steps and one release); nothing is built, and no red test is written.
- **Severity:** Medium, by the board's words a **false red** and a missing capability, since [bug 1144](./fixed/1144-a-node-a-rules-own-function-keeps-is-not-the-node-the-next-call-is-handed.md)'s fix of 2026-12-29. It was High until then: the first rule of its own that walked an import into such a file was refused, so the first run of a JavaScript project that writes its types in comments broke. That rule is judged now, on ts-morph's tree of the project. What is left is the section below. It fails closed: nothing passes by a refusal. A project of TypeScript alone meets it seldom.
- **Origin:** self-found · the fix of [bug 1134](./fixed/1134-eight-type-files-most-projects-have-are-still-refused-and-five-jsdoc-forms-are-placed-otherwise.md), which asked every installed JSDoc comment of the engine, 2026-12-29
- **Reported:** 2026-12-29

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

| the rule                                                              | 0.16.0 | 1.0.7 and this tree | this tree, with no ts-morph installed |
| --------------------------------------------------------------------- | ------ | ------------------- | ------------------------------------- |
| eess's own `notContain(call('eval'))` and `notImportFrom(…)`          | judged | judged              | judged                                |
| eess's own `smells.duplicateBodies()`, a tag inside a function's body | judged | **refused**         | **refused**                           |
| a predicate that reads the text of the file it is handed              | judged | judged              | **refused**                           |
| a predicate that reads the comment's own nodes in that file           | judged | judged              | **refused**                           |
| a predicate that walks an import into the file, and reads nothing     | judged | **refused**         | **refused**                           |
| a predicate that walks an import into it and reads its functions      | judged | **refused**         | **refused**                           |
| a matcher written by hand, over the calls of the file                 | judged | **refused**         | **refused**                           |

**Since [bug 1144](./fixed/1144-a-node-a-rules-own-function-keeps-is-not-the-node-the-next-call-is-handed.md)** the same project is
judged so, and the plan below is kept for what is left:

| the rule                                                              | with `ts-morph` | with no `ts-morph` where the project finds it         |
| --------------------------------------------------------------------- | --------------- | ----------------------------------------------------- |
| eess's own rules but `duplicateBodies()`                              | judged          | judged                                                |
| **any** predicate or condition of its own, over any file              | judged          | **refused**, where one handed another file was judged |
| a matcher written by hand, over the calls of the file                 | **refused**     | **refused**                                           |
| eess's own `smells.duplicateBodies()`, a tag inside a function's body | **refused**     | **refused**                                           |

A package outside the project that holds such a file still refuses a function that walks into it. With pnpm the peer is
installed where eess-ts finds it and the project does not, so "no `ts-morph`" is every such project that does not declare it
itself; to look beside eess-ts as well is not decided ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
clause 6 numbers a view by the project's own). And the run reads a ts-morph project it would not need: 2 to 5 s.

**And a baseline.** In such a file a finding of eess's own `property()`, `expression()` or `comment()` matcher has no identity, since the
engine names it off the walk it does not have, and a baseline knows it by its message: one written by 0.16.0 matches none
there. The day the file is read, a baseline written meanwhile reports those findings once more, as it did for
[bug 1134](./fixed/1134-eight-type-files-most-projects-have-are-still-refused-and-five-jsdoc-forms-are-placed-otherwise.md)'s forms.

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

## Root cause

A view of a file is built whole or not at all (`file_view`, `native/crates/eess-ts-native/src/host_view.rs`), and the port of
TypeScript's JSDoc parser (`native/crates/eess-ts-native/src/ts_kinds/jsdoc.rs`) refuses these tags by name. So one comment the
port does not read takes the whole file with it, for a function that never looks at a comment.

## Fix

Not built. Decided 2026-12-29, under the owner's delegation: **the comments are read, as TypeScript reads them**, in five steps
and one release. The other way, a view with the unread comment left out and a refusal where a function asks for it, is not
built (below).

### The five steps

Each adds to those above it. "Packages" are the 84 whose JavaScript holds a refused comment, counted when none is left.

| step | what is read                                                            | tasks  | `.js` files read, of 419 | packages |
| ---- | ----------------------------------------------------------------------- | ------ | ------------------------ | -------- |
| 1    | `@import`                                                               | 2      | 144 (34.4%)              | 12       |
| 2    | `@typedef`                                                              | 2      | 296 (70.6%)              | 31       |
| 3    | types that are not read today                                           | 3      | 334 (79.7%)              | 43       |
| 4    | `@callback` and `@overload`                                             | 1      | 374 (89.3%)              | 59       |
| 5    | `@type`, `@this`, `@enum` with no braces; `@param`, `@see` with no name | 1 to 2 | **404 (96.4%)**          | 75       |
|      | the comparison, the identity test, the pages                            | 1      |                          |          |

The four tags alone are 720 of the 907 refused comments and give 327 files (78.0%): 31 of the 720 hold something else that is
not read, 23 of them a type. Tasks are of about an hour, estimated.

- **`@import`**: the clause by TypeScript's ordinary scanner, a line's leading `*` a token (ts-morph shows it as one): default,
  `* as`, named with `type` and `as`; the specifier; `with { … }`. eess's own import rules read such a clause already, as
  text and with no nodes (`native/crates/eess-ts-native/src/reader/jsdoc.rs`).
- **`@typedef`**: the name, also dotted and on the next line; the comment before the properties; `@property` as `@param` is
  read, nested ones too; a `@type` among them; where the tag ends, which has three cases.
- **`@callback`, `@overload`**: a signature of the `@param` tags after it and at most one `@returns`, each read today.
- **Types**: `x is T` (17 files), `*` inside another type (8), `function(…)` inside one (6), JSDoc name paths such as
  `Mark~options` and `external:AST` (4), a few single ones. `function(…)` is the least certain: oxc does not parse it inside
  another type, so it is read piece by piece, as a union with a function member is.
- **No braces**: the type ends where TypeScript's parser stops, which is found by scanning.

**One release for all five.** A file that becomes readable gives its findings of `property()`, `expression()` and `comment()`
another identity, as [bug 1134](./fixed/1134-eight-type-files-most-projects-have-are-still-refused-and-five-jsdoc-forms-are-placed-otherwise.md) did,
and an adopter's baseline reports them once more: once, not up to five times.

**What stays refused, by name**: 15 of the 419 files, by six rare forms (a comment inside a type, unmatched brackets, an empty
type, a template type, a type that starts on the line after its brace, an unclosed brace), and `lib.dom.d.ts`, whose four
comments say "the @import at-rule" in prose, which TypeScript reads as an expression.

**What it can get wrong** is a node misplaced or missing, in silence. It is held as every form read so far: recorded cases from
ts-morph, every installed comment compared before and after (`native/conformance/replay/ts-comments.mjs`), and the types of
five packages (`packages/ts/tests/the-types-every-project-has.test.ts`).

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

- [x] A rule whose own predicate walks an import into a file of the project with one of the four tags is judged, by ts-morph's tree ([bug 1144](./fixed/1144-a-node-a-rules-own-function-keeps-is-not-the-node-the-next-call-is-handed.md)).
- [x] The decision, recorded with what was measured (above).
- [ ] Red test written first, through the public door: a matcher written by hand over a file with `@typedef`, and with no `ts-morph` a predicate that walks into it, are judged.
- [ ] The same for a predicate, a condition and a matcher written by hand, and for each of the four tags, and it reads the comment's nodes as ts-morph does.
- [ ] 404 of the 419 files are read, by the count above asked again.
- [ ] No installed comment that is judged today is refused or answered otherwise, unless ts-morph answers it so.

Deferred: none
