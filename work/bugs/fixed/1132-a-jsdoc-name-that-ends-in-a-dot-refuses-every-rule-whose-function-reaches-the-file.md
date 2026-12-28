# Bug 1132: a JSDoc name that ends in a dot refuses every rule whose function reaches the file, and React's own types hold such lines

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-jsdoc-name-ending-in-a-dot`: the view holds the missing name TypeScript's tree holds, in all four places.
- **Severity:** High. Not a false green: the rule is refused and the run fails. It is graded by the last clause of the lane's High, a broken first run: a predicate that follows imports is refused in nearly every React project, since `@types/react` itself holds such lines, and nothing the author can do to the rule's own code cures it. **A regression of the native engine**: `@nielspeter/eess-ts` 0.16.0, the last release before 1.0, judged the same rule file (below).
- **Origin:** inbound · the second Python adopter, which also has a Next.js site held with eess-ts, 2026-12-28; reproduced here on an invented project before it was recorded
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-29

## Symptom

An ordinary sentence's full stop after the name in `@see` or in `{@link}`:

```ts
/**
 * The words of a button.
 * @see button-label.
 */
export const label = 'Save'
```

A rule whose own function reaches the file, here by `getImportDeclarations()` and then
`getModuleSpecifierSourceFile()`, with nothing read of the file it leads to, is refused:

```
eess-native declined rule "walk/see" (rule-kind-not-ported): the native view of …/labels.ts is not built: a dotted JSDoc @see name with no name after the dot
```

`{@link button-label.}` gives the same with "a dotted name in a JSDoc link with no name after the dot".

`@types/react` 19.3.0 holds such a line in its `index.d.ts` (line 2596, `@see aria-label.`), so a predicate that walks
imports meets it in any project that imports React and has its types installed. A predicate that reads only the
file's `getFullText()` is judged, and so are the built-in rules.

## Reproduction

In a new, empty folder:

```bash
mkdir src
printf "import { label } from './labels'\nexport const text = label\n" > src/form.ts
printf "/**\n * The words of a button.\n * @see button-label.\n */\nexport const label = 'Save'\n" > src/labels.ts
printf '{ "compilerOptions": { "module": "esnext", "moduleResolution": "bundler" }, "include": ["src"] }\n' > tsconfig.json
printf '{ "name": "see-dot", "private": true, "type": "module" }\n' > package.json
npm install --silent --no-audit --no-fund @nielspeter/eess-ts@1.0.7 ts-morph@28 typescript@5
cat > walk.rules.mts <<'RULES'
import { definePredicate, modules, project } from '@nielspeter/eess-ts'
import type { SourceFile } from 'ts-morph'
const p = project('tsconfig.json')
const importsAFile = definePredicate<SourceFile>('import a file of the project', (f) =>
  f.getImportDeclarations().some((d) => d.getModuleSpecifierSourceFile() !== undefined))
export default [
  modules(p).that().satisfy(importsAFile).should().notImportFrom('**/nowhere/**').rule({ id: 'walk/see', because: 'x' }),
]
RULES
npx eess-ts check walk.rules.mts
```

On 1.0.7: refused, exit 1. On 0.16.0, whose own functions read ts-morph's tree, the same rule file is judged:
`✓ eess-ts — 3 rules across 1 file · 0 failing`, exit 0 (one install and one run, 2026-12-28, over this project with a
`{@link}` file beside it).

## Root cause

TypeScript's parser accepts the name with no error that stops it: `button-label.` is a `QualifiedName` whose right
side is a missing identifier, a node with no text and no width right after the dot. The engine's port of that parser
(`native/crates/eess-ts-native/src/ts_kinds/jsdoc.rs`) declines instead, in four places: a name in a link, a parameter's
name, the name after `@see`, and the class name of `@augments` and `@implements`. A view is built whole or not at all,
so one such comment anywhere in a file refuses the file.

## Fix

**The missing name is a node, as TypeScript makes it.** The way was there: the same port already gave a parameter's name
written `...name` its missing parts. Now each of the four places gives one (`missing_name`), an `Identifier` with no text
and no width, right after the dot and before the spaces the scanner passed, and leaves the token after the dot to the
comment that follows. What TypeScript's own scanner tells apart is told apart:

| after the dot                                          | what the view holds, as ts-morph's own tree does                                   |
| ------------------------------------------------------ | ---------------------------------------------------------------------------------- |
| the comment's end, `}`, a line whose first mark is `*` | the name and a missing one after the dot                                           |
| a space and a word (`button-label. More`)              | the word is the name's last part, its space before it                              |
| a space and a reserved word (`button-label. if`)       | after `@see` a missing one; in a link the word                                     |
| a line with no `*`, two words on it                    | after `@see` a missing one; in a link the first word                               |
| another dot (`a..`)                                    | a missing one for each dot, one in the other                                       |
| two more dots (`a...`), a digit (`a.5`)                | no dotted name in a link or after `@see`: the name ends before the dots            |
| `<` (`Array.<string>`)                                 | after `@see` the name before the dot; after `@extends` a missing one and the types |

**Four neighbours are mended by it**, since the lines that read a name's next token are the ones it changes: the end of
`/** @extends Base */`'s tag was one character short, `@extends Base <string>` was given type arguments TypeScript does not
read there, the text between an `@see` name and a `{@link}` started after its space, and `@see name.default` took the
reserved word for a name. Each is a recorded case.

**Still refused, by name, as before**: a type after such a parameter's name (`@param label. {string}`), a digit after it
(`@param label.5`) and a member after `@see`'s (`@see button.#label`).

## What the types of real packages answer

The whole of each file, node by node, against ts-morph's own answers (kind, positions, parent, and every accessor the view
answers):

| the files                                                              | before                        | now                                         |
| ---------------------------------------------------------------------- | ----------------------------- | ------------------------------------------- |
| `@types/react` 19.3.0 (13)                                             | 2 refused, `index.d.ts` among | all built, 65,204 nodes, no difference      |
| `@types/react-dom` 19.3.0 (14) and `csstype`, which React's types read | all built                     | all built, 75,230 nodes, no difference      |
| `@types/node` 24.19.5 (72)                                             | 3 refused, by another form    | the same 3; the other 69 with no difference |

A rule that walks the imports of a project that uses `react`, `react-dom` and `next/link` is judged, and finds the server
module planted behind a browser component. **A walk that goes on into `next`'s own types is still refused**, by another form:
[bug 1134](../1134-eight-type-files-most-projects-have-are-still-refused-and-five-jsdoc-forms-are-placed-otherwise.md) holds what the
look over 1,866 type files found.

## Verification

- [x] Red test written first, through the public door: a rule whose own predicate walks the imports of a file into one with such a comment is judged, and reads its nodes as ts-morph does (`packages/ts/tests/a-jsdoc-name-that-ends-in-a-dot.test.ts`, one project for each of the four places; eight tests, red on the unchanged tree, each by its own place's refusal).
- [x] The view equals ts-morph's own for each of the four places, with the forms TypeScript's scanner reads differently: 4 files of recorded cases, 1,718 nodes (`native/conformance/cases/ts-view/names-ending-in-a-dot.json`), all four refused before. Recorded from ts-morph by `native/conformance/record/ts-view.mjs`, written anew since the first recorder stayed in the lab; asked again for the 216 files that one recorded, it answers each as recorded.
- [x] The view of React's own types is built and equals ts-morph's, and a walk over a project that imports React is judged (above).
- [x] The recorded view cases that were there are unmoved: 216 files, 102,559 nodes and 52,853 accessors, all identical before and after.
- [x] The reproduction above, run on this tree: `✓ eess-ts — 1 rule across 1 file · 0 failing`.

Deferred: [bug 1134](../1134-eight-type-files-most-projects-have-are-still-refused-and-five-jsdoc-forms-are-placed-otherwise.md), the forms
still refused.
