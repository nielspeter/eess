# Bug 1140: one `@typedef`, `@callback`, `@overload` or `@import` in a file refuses every rule whose own function reaches it

## Status

- **State:** Draft. Measured on this tree, on `@nielspeter/eess-ts` 1.0.7 and on 0.16.0, over an invented project; no red test written, and the direction below is a design to be decided.
- **Severity:** High, by the measure of [bug 1132](./fixed/1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md): a regression of the native engine, which refuses rules over code that is ordinary and right, with nothing the rule's author can do in the rule but keep away from the file. It fails closed: nothing passes by it. It is felt in a project with JavaScript in it, where these tags are how types are written; a project of TypeScript alone meets it seldom.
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

## The direction, to be decided

**A comment eess cannot read refuses when a function asks for that comment, and not when its file is reached.** The view of
the file is built. Where the comment stands, it holds a node that says what it is, a `JSDoc` with its span and text, and that
its inside is not read. A function that asks for the inside (its tags, its children, or a walk of the file's nodes that comes
to it) is refused there, by the name and the remedy it has today. One that reads imports, functions or text is judged.

**What it must not become: a comment handed to a function with something missing and nothing said.** `getDescendants()`,
`getDescendantsOfKind(…)`, `forEachDescendant(…)`, `getJsDocs()`, `getChildren()` and a matcher's candidates must each refuse
where they would have come to a node that is not there, also where the kind asked for is no JSDoc kind: a `@typedef` holds
identifiers and types, and a search for `Identifier` that leaves them out is a wrong answer given as a right one. That is the
hard part, and why this is a decision: a walk of the whole file is common, so it may refuse nearly as often as today
unless the tags themselves are read. [ADR-009](../../adr/009-agent-first-failure-surfaces.md) and
[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 ("the view never returns `undefined` for a
missing method") are what holds it.

**The other way** is to read the tags, as TypeScript does. `@typedef`, `@callback`, `@overload` and a real `@import … from '…'` are four
finite shapes, and with them 716 of the 907 comments refused today are read; the prose of `lib.dom` is not, since it takes a
port of TypeScript's expression parser that yields nodes. The two ways do not exclude each other: the first takes the sting
out of whatever stays unread, the second makes the unread rare.

**Size**, in tasks of about an hour each, none started:

1. A spike, time-boxed: which accessors of the view can come to an unread comment, and what each does today; how often a rule of the installed examples and of eess's own tests would still be refused under the first way alone. It ends in the decision.
2. The unread comment as a node of the view, in the engine and its schema (`eess-ts-file-view`).
3. The host's refusals at each accessor of task 1, each with a red test, and one test that no walk passes over an unread comment in silence.
4. The element handed from ts-morph's tree for a file without a view: whether it is still needed, since every file then has one.
5. `@typedef` with its `@property` tags. 6. `@callback` and `@overload`, which share a signature. 7. `@import` with a clause and a specifier.
6. The comparison over every installed comment and the five packages' types (`packages/ts/tests/the-types-every-project-has.test.ts`), and the pages.

## Verification

- [ ] The decision, recorded with what the spike measured.
- [ ] Red test written first, through the public door: a rule whose own predicate walks an import into a file with `@typedef` is judged.
- [ ] A function that reads the inside of a comment eess does not read is refused, at each accessor that can come to it, and never answered with less than is there.
- [ ] No installed comment that is judged today is refused or answered otherwise, unless ts-morph answers it so.

Deferred: none
