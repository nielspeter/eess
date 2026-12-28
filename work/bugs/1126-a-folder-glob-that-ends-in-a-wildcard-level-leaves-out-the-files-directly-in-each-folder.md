# Bug 1126: a folder glob that ends in a wildcard level leaves out the files directly in each folder

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released (`@nielspeter/eess` 1.0.6, `eess-binding` 1.1.0, from npm, TypeScript 5.9.3, Node 24), on an invented project; stock's reading taken from its source and from picomatch 4, both read and the second run. No red test written.
- **Severity:** High — **false green**, in released code. `resideInFolder('src/core/*/**')` reads as "everything under each folder of `src/core`" and selects only what lies a level deeper: the files directly in `src/core/http` are not subjects. A rule over that selector is green while one of them breaks it, its count of examined is one where the author believes three, and nothing says so. Graded by [bug 0685](./fixed/0685-overlapping-slice-globs-silently-empty-a-slice.md) (High: globs that silently leave files out of what a rule judges), which is the nearest earlier case of a selection narrower than it reads; [bug 0174](./0174-eess-ts-reports-a-clean-gate-with-no-denominator.md) is why the author cannot see it, since no run of eess-ts prints what a rule examined. The form is not a slip: `'src/features/*/**'` is how a rule names "each feature".
- **Origin:** self-found · measuring [bug 1119](./1119-the-dead-glob-findings-remedy-for-a-parenthesis-leaves-a-folders-own-files-out.md), 2026-12-28, whose remedy leads into it
- **Reported:** 2026-12-28
- **Scope:** eess-ts's `resideInFolder` as a selector, on every subject. eess-py's `reside_in` and eess-md's `reside_in_folder` do not share it (one run each, below).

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

Not built; the direction only, and a decision first. Either `resideInFolder(g)` holds for a file wherever `g` matches
the file's folder or, where `g` ends in `/**`, the file's own path (so that "under each folder of" reads as it is
written), which moves recorded answers and is a decided answer for each; or the reading stays and a selector whose
last level before `/**` holds a wildcard, and which thereby leaves files out that the same glob matches as a file path,
says so as a finding of the rule. A count of what each rule examined on a green run
([bug 0174](./0174-eess-ts-reports-a-clean-gate-with-no-denominator.md)) would let an author see either.

## Verification

- [ ] The decision is written here: the reading moves, or the narrowing is said.
- [ ] Red test written first, through `rule.check()` and `eess-ts check`: the rule over `'src/core/*/**'` above does not pass in silence over `backend.ts`; red today.
- [ ] The condition `resideInFolder('src/core/*/**')` says of `backend.ts` what the decision makes true.
- [ ] A sabotage row for the branch that decides; the recorded cases that move are decided answers, each with this record.

Deferred: none
