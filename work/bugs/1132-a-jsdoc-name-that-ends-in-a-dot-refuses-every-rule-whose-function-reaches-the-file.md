# Bug 1132: a JSDoc name that ends in a dot refuses every rule whose function reaches the file, and React's own types hold such lines

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released, on an invented project of four lines, and the cause read at the sources. No red test written.
- **Severity:** High. Not a false green: the rule is refused and the run fails. It is graded by the last clause of the lane's High, a broken first run: a predicate that follows imports is refused in nearly every React project, since `@types/react` itself holds such lines, and nothing the author can do to the rule's own code cures it. **A regression of the native engine**: `@nielspeter/eess-ts` 0.16.0, the last release before 1.0, judged the same rule file (below).
- **Origin:** inbound · the second Python adopter, which also has a Next.js site held with eess-ts, 2026-12-28; reproduced here on an invented project before it was recorded
- **Reported:** 2026-12-28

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

Not built.

## Verification

- [ ] Red test written first, through the public door: a rule whose own predicate walks the imports of a file into one with such a comment is judged.
- [ ] The view equals ts-morph's own for each of the four places, with the forms TypeScript's scanner reads differently, by recorded cases.
- [ ] The view of React's own types is built and equals ts-morph's, and a walk over a project that imports React is judged.
- [ ] The recorded view cases that were there are unmoved.

Deferred: none
