# Bug 1126: a folder glob that ends in a wildcard level leaves out the files directly in each folder

## Status

- **State:** Fixed — 2026-12-29, on the branch `fix-eess-ts-folder-glob-names-its-own-files`. Reproduced first on `@nielspeter/eess-ts` 1.0.7 as released (`@nielspeter/eess` 1.0.6, `eess-binding` 1.1.0, from npm, TypeScript 5.9.3, Node 24), on an invented project; stock's reading taken from its source and from picomatch 4, both read and the second run.
- **Severity:** High — **false green**, in released code. `resideInFolder('src/core/*/**')` reads as "everything under each folder of `src/core`" and selects only what lies a level deeper: the files directly in `src/core/http` are not subjects. A rule over that selector is green while one of them breaks it, its count of examined is one where the author believes three, and nothing says so. Graded by [bug 0685](./0685-overlapping-slice-globs-silently-empty-a-slice.md) (High: globs that silently leave files out of what a rule judges), which is the nearest earlier case of a selection narrower than it reads; [bug 0174](../0174-eess-ts-reports-a-clean-gate-with-no-denominator.md) is why the author cannot see it, since no run of eess-ts prints what a rule examined. The form is not a slip: `'src/features/*/**'` is how a rule names "each feature".
- **Origin:** self-found · measuring [bug 1119](../1119-the-dead-glob-findings-remedy-for-a-parenthesis-leaves-a-folders-own-files-out.md), 2026-12-28, whose remedy leads into it
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-29
- **Scope:** eess-ts's `resideInFolder` as a selector, on every subject, and the `scope` of eess-crossvalidate's `diagramMatchesCode` and `embeddedDiagramsMatchCode`, found in the review of the fix. eess-py's `reside_in` and eess-md's `reside_in_folder` do not share it (one run each, below).

## Symptom

```
src/core/http/backend.ts            import fs from "node:fs"
src/core/http/generated/client.ts
src/core/text/trim.ts
```

| the selector                                   | selects                                                         |
| ---------------------------------------------- | --------------------------------------------------------------- |
| `modules … resideInFolder('src/core/http/**')` | `http/backend.ts`, `http/generated/client.ts`                   |
| `modules … resideInFolder('src/core/**')`      | all three                                                       |
| `modules … resideInFolder('src/core/*/**')`    | **`http/generated/client.ts` alone**                            |
| `modules … resideInFolder('src/*/*/**')`       | **`http/generated/client.ts` alone**                            |
| `modules … resideInFolder('**/ht*/**')`        | **`http/generated/client.ts` alone** (`'**/http/**'`: both)     |
| `modules … resideInFile('src/core/*/**')`      | all three                                                       |
| `classes … resideInFolder('src/core/*/**')`    | the class of `generated/client.ts`, not the one of `backend.ts` |
| `functions … resideInFolder('src/core/*/**')`  | none: the function of `backend.ts` is left out                  |

And a rule over it:

```
modules(p).that().resideInFolder('src/core/*/**').should().notImportFrom('node:fs')      examined 1, found 0
modules(p).that().resideInFolder('src/core/http/**').should().notImportFrom('node:fs')   examined 2, found 1: backend.ts imports "node:fs"
```

The first is green over `backend.ts`, which imports what the rule forbids.

**What matches a folder path, and what does not** (one run each):

- `resideInFolder` as a selector, on modules, classes and functions: leaves the files out, as above.
- `resideInFolder` as a condition (`….should().resideInFolder('src/core/*/**')`): reports `backend.ts` and `trim.ts`
  as not residing there ("resides in folder 'src/core/http' which does not match 'src/core/\*/\*\*'"). The same reading,
  on the red side: a finding that is not true to how the glob reads, and no pass.
- `resideInFile('src/core/*/**')` and an import target (`notImportFrom('src/core/*/**')`): asked of a file's path, and
  right.
- eess-py's `reside_in("depot/core/*/**")` examines the same two modules as `"depot/core/http/**"`; eess-md's
  `reside_in_folder("docs/*/**")` examines the same two documents as `"docs/guides/**"`. Neither shares it.
- The `scope` of eess-crossvalidate, which is `resideInFolder` over the project's classes: shares it. With
  `scope: 'src/core/*/**'` a diagram that holds the class of `generated/client.ts` alone agreed with the code, and one that
  held each class was told that two of them have "no matching TS class".

## Reproduction

In a new, empty folder:

```bash
mkdir -p src/core/http/generated src/core/text
printf '{ "name": "web", "private": true, "version": "0.1.0" }\n' > package.json
printf '{ "compilerOptions": { "strict": true, "noEmit": true, "module": "esnext", "moduleResolution": "bundler" }, "include": ["**/*.ts"], "exclude": ["node_modules"] }\n' > tsconfig.json
printf 'import fs from "node:fs"\nexport const address = String(fs)\nexport class Backend {}\nexport function call() { return 1 }\n' > src/core/http/backend.ts
printf 'export const client = 1\nexport class Client {}\n' > src/core/http/generated/client.ts
printf 'export const trim = (s: string) => s.trim()\n' > src/core/text/trim.ts
npm install --silent --no-audit --no-fund @nielspeter/eess-ts@1.0.7 typescript@5
cat > folders.rules.mts <<'EOF'
import { classes, functions, modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
const rel = (f: any) => f.getFilePath().replace(process.cwd() + '/', '')
for (const glob of ['src/core/http/**', 'src/core/**', 'src/core/*/**', 'src/*/*/**', '**/http/**', '**/ht*/**']) console.log('modules resideInFolder', JSON.stringify(glob), JSON.stringify(modules(p).that().resideInFolder(glob).subjects().map(rel)))
console.log('modules resideInFile "src/core/*/**"', JSON.stringify(modules(p).that().resideInFile('src/core/*/**').subjects().map(rel)))
console.log('classes resideInFolder "src/core/*/**"', JSON.stringify(classes(p).that().resideInFolder('src/core/*/**').subjects().map((c: any) => c.getName())))
console.log('functions resideInFolder "src/core/*/**"', JSON.stringify(functions(p).that().resideInFolder('src/core/*/**').subjects().map((f: any) => f.getName())))
const found = (rule: any) => { const v = rule.violations(); return `examined ${v.examined}, found ${v.length}` }
console.log('rule over "src/core/*/**":', found(modules(p).that().resideInFolder('src/core/*/**').should().notImportFrom('node:fs')))
console.log('rule over "src/core/http/**":', found(modules(p).that().resideInFolder('src/core/http/**').should().notImportFrom('node:fs')))
console.log('as a condition:', found(modules(p).that().resideInFile('src/core/**').should().resideInFolder('src/core/*/**')))
export default []
EOF
npx eess-ts check folders.rules.mts 2>&1 | grep -E '^(modules|classes|functions|rule|as a)'
```

## Root cause

`resideInFolder` is the one selector that is asked of a folder and not of a file: its glob is of the kind "parent-dir"
(`Kind::ParentDir`, `native/crates/eess-ts-native/src/vacuity.rs:22`), matched against the folder a file lies in. So
`'src/core/*/**'` is asked of `src/core/http` for `backend.ts`, and of `src/core/http/generated` for `client.ts`.

In the family's glob language a trailing `/**` holds for the folder named before it only where that name is written
out. picomatch 4 answers, run here:

```
isMatch('src/core/http', 'src/core/http/**')   true
isMatch('src/core/http', 'src/core/*/**')      false
isMatch('src/core/http', 'src/core/ht*/**')    false
isMatch('src/core/http/backend.ts', 'src/core/*/**')   true
```

The path of the file matches; the path of its folder does not, unless the last level before `/**` is a plain name.

**Stock answers the same, by reading.** eess-ts at 8595143 matched the same way: "the test below reads the directory
portion, so this glob is matched against the immediate parent and nothing else. It is the only selector in `src/` that
does" (`packages/ts/src/predicates/identity.ts` there, `resideInFolder`), with picomatch as its matcher. So this is no
regression of the native engine: it is how `resideInFolder` has read since before the family, and the recorded
answers hold it.

## Fix

**The decision (2026-12-29): the reading moves.** A glob asked of a folder that closes in `/**` holds for the folder it
names before that as well, whatever that level ends in. So "under each folder of `src/core`" is what `'src/core/*/**'`
selects, as eess-py's `reside_in` and eess-md's `reside_in_folder` read it already.

- **One constructor** in the kernel, `PathGlob::folder` (`native/crates/eess-kernel-native/src/path_universe.rs`), is asked
  by every site that asks the folder a file lies in: `resideInFolder` as a selector and as a condition, on every subject; the
  presets' options that become one; `strictBoundaries`' `folders`; the `scope` of eess-crossvalidate's diagrams; and the
  checks of a dead glob, in the project and on disk, which must read as the selector does, or a live one would be called
  dead. The matcher of
  [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) is one of them.
- **The choice has a name.** The constructor beside it was `PathGlob::new`, which says nothing of what the glob is asked
  of, and the first fix left the `scope` with it. It is `PathGlob::file` now, for a file's path, and there is no other but
  `PathGlob::import`.
- **How the sites were found, the second time:** each place in the engines of the family that compiles a glob, by the
  constructors of `PathGlob` and of the kernel's `Glob`, read for what it is matched against. Outside eess-ts and `scope`, all are
  asked of a file's own path, or of one name in it, but one: the `fromFolders` of eess-md's `vocabulary`, below.
- **It is asked of the folder, not of the file's own path,** which was the first direction: `src/core/!(text)/**` would then
  have taken `src/core/root.ts` for a folder of `core` that is not `text`.
- **An exclusion reads the same,** and this is what it costs. `not(resideInFolder('src/core/*/**'))` and
  `resideInFolder('!src/core/*/**')` left files in that their text names, so such files were judged, and are not now. A
  selection and its complement have to stay each other's; the changeset opens with it.
- **Not chosen:** keeping the reading and saying so by a finding, which turns every such rule red, also where the files left
  out are clean, and leaves one word with two meanings in the family; and documentation alone, which leaves the pass.

**No recorded answer moved.** 1,075 folder steps and 2,394 uses in recorded text hold 329 distinct folder globs, and none ends so;
nor does one of this repository's rules, docs or examples. The answer is an intended difference from stock, held by the
tests below.

In the same branch, for they are asked at the same sites: one glob of `or(…)`, or of repeated `inFolder(…)`, that misreads a
folder's name beside a live one, which [bug 1131](../1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md)
held.

**Not covered:** a glob that ends in `/**/*` or in `/**/**`
([bug 1145](../1145-a-folder-glob-that-ends-in-a-wildcard-after-a-globstar-leaves-out-direct-files.md)). And
`vocabulary({ fromFolders: 'docs/*/**' })` of eess-md, which lists folders by their names and selects no file: it gives the
names of the folders inside each folder of `docs`, and not of those themselves. A name it lacks is a finding, and no pass;
its guide writes `'src/contexts/*'`.

## The branches that decide, and what holds them

| broken                                                    | red                                                                               |
| --------------------------------------------------------- | --------------------------------------------------------------------------------- |
| a folder glob holds only as a file glob does              | `a_boundary_is_found_by_the_folder_its_glob_names`                                |
| a selection asks the folder as a file                     | `every_step_that_asks_a_folder_reads_the_one_its_glob_names`                      |
| a condition asks the folder as a file                     | `every_step_that_asks_a_folder_reads_the_one_its_glob_names`                      |
| a condition of a function asks the folder as a file       | `every_step_that_asks_a_folder_reads_the_one_its_glob_names`                      |
| a live folder glob is called dead                         | `every_step_that_asks_a_folder_reads_the_one_its_glob_names`                      |
| a folder on disk is read as a file in the diagnosis       | `a_folder_glob_names_the_folder_on_disk_too`                                      |
| a folder on disk is taken for a file of that name         | `a_folder_glob_names_the_folder_on_disk_too`                                      |
| doctor's reading asks the folder as a file                | `a_folder_glob_is_alive_by_the_folder_it_names`                                   |
| the engine's preset asks the boundaries' folder as a file | `strict_boundaries_finds_the_folder_its_glob_names`                               |
| the discovery asks the boundaries' folder as a file       | `a_boundary_is_found_by_the_folder_its_glob_names`                                |
| a glob beside a live one is not asked                     | `a_misread_glob_beside_a_live_one_is_said`                                        |
| it is said for each place of the selection                | `a_misread_glob_beside_a_live_one_is_said`                                        |
| duplicateBodies does not ask its folders                  | `a_misread_folder_of_a_detector_is_said`                                          |
| inconsistentSiblings does not ask its folders             | `a_misread_folder_of_a_detector_is_said`                                          |
| duplicateBodies is refused before it is told              | `a_misread_folder_of_a_detector_is_said`                                          |
| inconsistentSiblings is refused before it is told         | `a_misread_folder_of_a_detector_is_said`                                          |
| a leading ./ is a level of the glob                       | `a_leading_dot_segment_and_a_class_of_one_letter_are_read_as_an_import_s_glob_is` |
| a way to write it loses its ./                            | `a_leading_dot_segment_and_a_class_of_one_letter_are_read_as_an_import_s_glob_is` |
| a selection led by ./ is told of a way that is dead       | `a_misread_glob_beside_a_live_one_is_said`                                        |
| the `scope` of a diagram asks the folder as a file        | `a-scope-names-its-own-folders.test.ts` of eess-crossvalidate, all three          |
| a class of one letter is read as that letter              | `a_leading_dot_segment_and_a_class_of_one_letter_are_read_as_an_import_s_glob_is` |

## Verification

- [x] The decision is written here: the reading moves.
- [x] Red test written first, through `rule.violations()`: `packages/ts/tests/core/a-folder-glob-names-its-own-files.test.ts`; 10 of its 15 cases red on the released engine, all green with the fix. The other five say what must not change, and list the places.
- [x] The condition `resideInFolder('src/core/*/**')` says nothing of `backend.ts`: it resides there.
- [x] `not(…)` and `'!…'` leave out what the selection holds, in the same test.
- [x] The `scope` of a diagram, through `diagramMatchesCode` and `embeddedDiagramsMatchCode`: `packages/crossvalidate/tests/a-scope-names-its-own-folders.test.ts`, 3 of 3 red before `scope` was asked as a folder.
- [x] The places of eess-ts's and eess-crossvalidate's public API that take a path glob are listed in the first file by what the glob is asked of, and the list is compared with `native/api/eess-ts.json` and `native/api/eess-crossvalidate.json`. A new one that is a text or a list of texts, with a name such as `glob`, `folder`, `scope`, `ignore` or `exclude`, fails until it is placed; one of another name is not seen.
- [x] done-otherwise: eess-ts's engine has no sabotage matrix, so each deciding branch was broken on its own and the tests of the two crates run against it: 20 of 20 red here, `scope` by the run before its fix, and the 40 that [bug 1142](./1142-a-slice-or-layer-whose-glob-misreads-a-folders-name-is-empty-and-says-nothing.md) lists still are.
- [x] done-otherwise: no recorded case moved, so no decided answer was written; the difference from stock is held by the engine's and the package's tests.

Deferred: 1 — [bug 1145](../1145-a-folder-glob-that-ends-in-a-wildcard-after-a-globstar-leaves-out-direct-files.md).
