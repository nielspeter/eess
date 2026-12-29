# Bug 1118: a condition's glob with an unescaped parenthesis passes over the import it forbids

## Status

- **State:** Fixed — 2026-12-28, on the branch `fix-eess-ts-condition-glob-matches-no-file`. Reproduced first on `@nielspeter/eess-ts` 1.0.7 as released (`@nielspeter/eess` 1.0.6, `eess-binding` 1.1.0, from npm, TypeScript 5.9.3, Node 24), on the invented project below; the test through `rule.violations()` red on that release's engine (19 of its 23 cases), green with the fix.
- **Severity:** High — **false green**, in released code. `notImportFrom('src/app/(staff)/**')` examines the module, finds nothing and passes while the module imports a file of that folder. The glob is not a slip of the hand: `(name)` is how a Next.js App Router project names a route group, and "the two route groups do not import each other" is the first rule such a project writes about them. Nothing in the run says the glob matched no file. Graded as the family grades a pass over what a rule forbids ([bug 1040](./1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md), [bug 1112](./1112-a-row-function-that-answers-no-list-passes-every-row.md)); [bug 1042](../1042-a-glob-whose-text-can-never-match-passes-a-rule-of-absence.md), its nearest kin, is Medium for texts that read as slips.
- **Origin:** self-found · found by this repository's own agent while it answered a second Python adopter's question on holding a Next.js App Router site with eess-ts, 2026-12-28; reproduced here on an invented project
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28

## Symptom

`src/app/(shop)/home/page.tsx` imports `@/app/(staff)/layout`. Rules over that one file:

| the condition                                                             | says                                           |
| ------------------------------------------------------------------------- | ---------------------------------------------- |
| `notImportFrom('src/app/(staff)/**')`                                     | **examined 1, found 0**                        |
| `notImportFrom('**/(staff)/**')`                                          | **examined 1, found 0**                        |
| `notImportFromWithOptions(['src/app/(staff)/**'], { ignoreTypeImports })` | **examined 1, found 0**                        |
| `onlyHaveTypeImportsFrom('src/app/(staff)/**')`                           | **examined 1, found 0**, with a notice (below) |
| `onlyImportFrom('src/app/(shop)/**')`                                     | examined 1, found 1: red, the safe way         |
| `notImportFrom('src/app/\\(staff\\)/**')`, `'src/app/[(]staff[)]/**'`     | examined 1, found 1                            |
| `notImportFrom('src/app/(staff)/layout.tsx')` (no wildcard)               | examined 1, found 1                            |

The matcher reads `(staff)` as a group, so the first glob asks for `src/app/staff/**`. picomatch 4 answers the same of
the same text (`isMatch('src/app/(staff)/layout.tsx', 'src/app/(staff)/**')` is false, and true of
`'src/app/staff/layout.tsx'`), so the reading is the family's glob language and not a fault of the matcher.

**The same text in a selector is caught.** `resideInFolder('src/app/(staff)/**')` fails with the unsuppressable "can
never match anything in this project" finding, which names the parentheses. So an author mends the selector, leaves
the same text in the condition beside it, and has a rule that reads right and cannot fail.

Three conditions pass in silence or nearly: `notImportFrom`, `notImportFromWithOptions`, and
`onlyHaveTypeImportsFrom`, whose run does print "1 allowlist rule passed without testing a single edge" on stderr and
exits 0. `onlyImportFrom` fails, because an allow-list that matches nothing forbids everything.

**The other dialects do not share it** (one run each, released packages): eess-py's
`not_import(files("depot/(staff)/**"))` fails the rule with "this rule's target files(…) names no file", and eess-md's
`corpus(roots=["docs/(old)/**"])` and `reside_in_folder("docs/(old)/**")` each fail as having loaded or examined
nothing.

## Reproduction

In a new, empty folder:

```bash
mkdir -p 'src/app/(staff)/rota' 'src/app/(shop)/home' src/core/http/generated src/components
printf '{ "name": "web", "private": true, "version": "0.1.0" }\n' > package.json
cat > tsconfig.json <<'EOF'
{
  "compilerOptions": {
    "target": "ES2017", "lib": ["dom", "dom.iterable", "esnext"], "allowJs": true, "skipLibCheck": true, "strict": true,
    "noEmit": true, "esModuleInterop": true, "module": "esnext", "moduleResolution": "bundler", "resolveJsonModule": true,
    "isolatedModules": true, "jsx": "preserve", "incremental": true, "paths": { "@/*": ["./src/*"] }
  },
  "include": ["**/*.ts", "**/*.tsx"],
  "exclude": ["node_modules"]
}
EOF
printf 'export default function StaffLayout({ children }: { children: unknown }) { return children }\n' > 'src/app/(staff)/layout.tsx'
printf 'export default function Rota() { return null }\n' > 'src/app/(staff)/rota/page.tsx'
printf 'export default function ShopLayout({ children }: { children: unknown }) { return children }\n' > 'src/app/(shop)/layout.tsx'
printf 'import StaffLayout from "@/app/(staff)/layout"\nexport default function Home() { return StaffLayout({ children: null }) }\n' > 'src/app/(shop)/home/page.tsx'
printf 'export const address = process.env.API_URL\n' > src/core/http/backend.ts
printf 'export type Order = { id: string }\nexport const orderSchema = { parse: (x: unknown) => x as Order }\n' > src/core/http/generated/client.ts
printf '"use client"\nimport { orderSchema, type Order } from "@/core/http/generated/client"\nexport function OrderForm(): Order { return orderSchema.parse({}) }\n' > src/components/OrderForm.tsx
npm install --silent --no-audit --no-fund @nielspeter/eess-ts@1.0.7 typescript@5
cat > globs.rules.mts <<'EOF'
import { modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
const found = (rule: any) => { try { const v = rule.violations(); return `examined ${v.examined}, found ${v.length}` } catch (e) { return String((e as Error).message).split('\n')[0].slice(0, 120) } }
const home = () => modules(p).that().resideInFile('src/app/\\(shop\\)/home/page.tsx').should()
for (const glob of ['src/app/(staff)/**', '**/(staff)/**', 'src/app/\\(staff\\)/**', 'src/app/[(]staff[)]/**', 'src/app/(staff)/layout.tsx']) console.log('notImportFrom', JSON.stringify(glob), found(home().notImportFrom(glob)))
console.log('notImportFromWithOptions', found(home().notImportFromWithOptions(['src/app/(staff)/**'], { ignoreTypeImports: true })))
console.log('onlyHaveTypeImportsFrom', found(home().onlyHaveTypeImportsFrom('src/app/(staff)/**')))
console.log('onlyImportFrom', found(home().onlyImportFrom('src/app/(shop)/**')))
console.log('resideInFolder', found(modules(p).that().resideInFolder('src/app/(staff)/**').should().notImportFrom('src/core/**')))
export default []
EOF
npx eess-ts check globs.rules.mts 2>&1 | grep -E '^(notImport|onlyHave|onlyImport|resideIn)'
```

## Root cause

A rule's globs are told apart by what they name, and one kind is never asked of the disk: "An import target or a
string literal: never read against the project's paths" (`Kind::Other`,
`native/crates/eess-ts-native/src/vacuity.rs:23`). The finding of a glob that can never match is made for a selector
(`dead_selectors`, `native/crates/eess-ts-native/src/vacuity.rs:1079`) and for no condition. That is on purpose: a rule
of absence may match nothing by design, since the code it forbids may be gone.

What that leaves unasked is whether the glob's text can name the file the author sees. Here it cannot: the folder
`src/app/(staff)` is on the disk, and the glob written with its name matches nothing in it.

[ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md), clause 3, names this gap
and does not close it: "An absence rule (`.notExist()`, `notImportFrom`) may match nothing by design; telling 'nothing
because the code is gone' from 'nothing because the glob is broken' is the existing dead-glob machinery's job, not this
ADR's." The ADR is Proposed, and says of itself that "nothing below binds". The machinery it hands the job to does not
read a condition's glob. [Bug 1042](../1042-a-glob-whose-text-can-never-match-passes-a-rule-of-absence.md) lists texts
that can never match any path; this text can match a path (`src/app/staff/…`), so it is not on that list and would not
be caught by it.

## The other folder names (2026-12-28, measured before the fix)

The parenthesis is one case of a property: the glob, written with a folder's real name, is read as another pattern
and does not match the folder. On the reproduction's project with a folder of each name added and a module that
imports a file of each, `@nielspeter/eess-ts` 1.0.7 as released answered `notImportFrom('src/app/<name>/**')`:

| the folder                        | 1.0.7 says                                                             |
| --------------------------------- | ---------------------------------------------------------------------- |
| `(staff)`, a route group          | **examined 1, found 0**                                                |
| `[...rest]`, a catch-all route    | **examined 1, found 0**                                                |
| `[[...opt]]`, an optional one     | **examined 1, found 0**                                                |
| `(.)photo`, an intercepting route | **examined 1, found 0**                                                |
| `{a,b}`                           | **examined 1, found 0**                                                |
| `[slug]`, a dynamic route         | found 1: picomatch 4 reads a class with no range in it as its text too |
| `@slot`, `+page`, `!bang`         | found 1                                                                |

picomatch 4.0.4 answers each the same (`isMatch('src/app/<name>/page.tsx', 'src/app/<name>/**')`), and also misses
folders named `[a-c]`, `a|b`, `@(x)` and `+(x)`. So the fix is stated by the property and holds no list of
characters.

## Fix

Built in the engine (`native/crates/eess-ts-native/src/misread.rs`, asked from `vacuity.rs` and `eval/judge.rs`), so
every host that writes eess-ts rules has it. Decided in a design first, on counts. A finding for every condition
glob that matches no file of the project would have turned red a large share of the recorded uses of an import
condition (of 1191, about 300 name a package, a `node_modules` path or a folder that is not there on purpose, by
their text) and 8 of this repository's own 15 import rules, each legitimate. Changing what a parenthesis means would
have left picomatch's language, which the engine ports line for line.

**The rule.** A glob is misread where, with a level of it read as the text it is and every other level as the glob
it is, it names a path that exists, and the glob as written does not match that path. A level can be read as text
only where it does not match its own text (so `[slug]`, `@slot`, every ordinary level and every escaped one are never
asked). A path has the names the engine reads the glob by: from the folder of any project of a workspace, and from the
repository's root for a `**/` glob.

**The property has a second half: an import that is there.** An import is matched by its specifier as well as by its
file, so `notImportFrom('@/app/(staff)/**')` passed over `import … from '@/app/(staff)/layout'`, and no path is called
that. Where the literal reading names an import the step reads, by any name the engine matches it by, and the glob as
written matches it by none, the rule has passed over the import it is written for. That is the false pass itself. The
finding names the import with its file and line, and no alias has to be known.

**What an import glob is asked of, in order:** the project's own files; one direct look at the place on disk it names
when read as text, where every level before the misread name is there by its own text; and the imports the rule
examines (a predicate's, those of every module). **An import condition asks no bounded instrument, so there is nothing
to run out and no pass by exhaustion** ([ADR-016](../../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md),
clauses 1 and 6). An earlier state of the branch asked the walk of the disk, and failed the rule where the walk gave
up. A repository beside a large data folder would then have been red for every import glob that holds a group or
braces. Falling back to the imports where the walk gave up is what clause 1 forbids: one rule red just under the
budget and green, with nothing said, just over it.

**What that gives up:** a glob with a wildcard before the misread name (`'**/apps/(old)/**'`), over a folder that is outside every
project and that no examined module imports, is silent. No import is passed over there; the early warning is lost, in
a repository of any size alike.

- **In an import condition** (`notImportFrom`, `notImportFromWithOptions`, `onlyHaveTypeImportsFrom`,
  `onlyImportFrom` and its options form, `dependOn`, `onlyBeImportedVia`): one finding of the rule itself for each
  such glob, in place of the rule's own, unsuppressable. It says what was written, how it is read, the folder or the
  import that is there, what to write, and what to write where the pattern is meant. Each way of writing the name that is offered
  was matched against the path first: for `{a,b}` the class form does not match, and only the `\` form is given.
- **In an import predicate** (`importFrom`, `notImportFrom`, under a `not`, `and` or `or` too): the same finding.
  `that().importFrom('src/app/(staff)/**').should().satisfy(notExist())` passed on 1.0.7 while a module imported
  the folder, and `that().notImportFrom(…)` selected that module.
- **A negated glob** is asked by the pattern behind its `!`: `onlyImportFrom('!src/app/(staff)/**')`, "anything but
  that folder", left nothing out and passed on 1.0.7. **A name escaped in part** (`(staff\\)`) is read by the name.
- **`onlyImportFrom`** was red already for a glob with no `!`, with "does not match any of […]" and no word of why. It
  now gives this finding in place of those.
- **In a selector** the dead-glob finding carries the same sentence where it said to "match that level with `*`"
  ([bug 1119](../1119-the-dead-glob-findings-remedy-for-a-parenthesis-leaves-a-folders-own-files-out.md)). And a
  rule of absence, `resideInFolder('src/app/(staff)/**').should().satisfy(notExist())`, passed on 1.0.7 ("examined 0,
  found 0") while the folder held two modules, which the escaped form finds. It is now the dead-glob finding too, by
  the same question asked of the same function; the finding is the one such a rule already gets where the disk
  contradicts it.
  A selector asks the walk of the disk, as its dead-glob finding does. Where the walk gave up, a rule of absence is the
  walk's own finding, as before, and is not passed.
- A folder that is not there is left alone: a rule of absence over code that is gone still passes
  ([ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) clause 3).

**Not covered.** Braces or a group around such names (`'src/app/{(staff),(admin)}/**'`) still pass over them, as do three rarer
spellings and a selection that is live by another glob:
[bug 1131](../1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md). A
glob written from the repository's root over a project in a folder of it (`'apps/web/src/app/(staff)/**'`) names
nothing in an import condition, with or without a parenthesis and escaped or not, so nothing is said of it here. A
condition that is `resideInFolder` fails the safe way. A slice or a layer
whose glob misreads a folder's name passed too, which the review of this fix found:
[bug 1142](./1142-a-slice-or-layer-whose-glob-misreads-a-folders-name-is-empty-and-says-nothing.md), whose table lists every place that takes a path glob and what each does. And `strictBoundaries` makes
globs of folders' names itself: [bug 1143](./1143-strict-boundaries-makes-a-glob-of-a-folders-name-and-misreads-it.md).

No recorded case moved and no decided answer was written. The engine's tests and its replays against stock 8595143,
the seam's tests, and the two replays through the Node host (382 host cases, 1469 answers of rule files) are green
with the fix, none of them different.

## Verification

- [x] Red test written first, through `rule.violations()`: `packages/ts/tests/core/a-glob-that-misreads-a-folders-name.test.ts`; 19 of its 23 cases red on the released engine (`eess-binding` 1.1.0), all green with the fix. The other four say what must not change.
- [x] The same for `notImportFromWithOptions`, `onlyHaveTypeImportsFrom`, `onlyImportFrom`, `dependOn` and `onlyBeImportedVia`: the engine's `a_condition_s_glob_that_misreads_a_folder_s_name_fails_the_rule`, each condition; the predicates: `a_predicate_s_glob_that_misreads_a_folder_s_name_fails_the_rule`.
- [x] A rule of absence over a folder that is not there, with no such literal name on the disk, still passes; a group that is meant as one is left alone.
- [x] Each escaped form the finding gives finds the import, in the same tests.
- [x] A glob over an alias fails the rule and names the import it passed over (reported as part of [bug 1131](../1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md), closed here): `names the import a glob over an alias passes over, by what the module wrote` in the same file, red on the branch before this half was built ("examined 1", no finding), green with it.
- [x] An import glob never asks the walk of the disk, and a walk's budget changes none of its answers: `an_import_s_glob_looks_at_one_place_on_disk_and_never_walks_it`.
- [x] The branches that decide are held by tests: the engine of eess-ts has no sabotage matrix, so each of 27 deciding branches was broken on its own and the engine's tests run against it: 27 of 27 red. [Bug 1142](./1142-a-slice-or-layer-whose-glob-misreads-a-folders-name-is-empty-and-says-nothing.md) lists them, with those added since.
- [x] The reproduction above, run on a build of the branch, fails `notImportFrom`, `notImportFromWithOptions` and `onlyHaveTypeImportsFrom` with the finding, and `eess-ts check` over one such rule exits 1.

- [x] deferred: slices and layers → [bug 1142](./1142-a-slice-or-layer-whose-glob-misreads-a-folders-name-is-empty-and-says-nothing.md); the preset that writes such globs → [bug 1143](./1143-strict-boundaries-makes-a-glob-of-a-folders-name-and-misreads-it.md); the spellings still not read → [bug 1131](../1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md).

Deferred: 3 — [bug 1142](./1142-a-slice-or-layer-whose-glob-misreads-a-folders-name-is-empty-and-says-nothing.md), [bug 1143](./1143-strict-boundaries-makes-a-glob-of-a-folders-name-and-misreads-it.md), [bug 1131](../1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md).
