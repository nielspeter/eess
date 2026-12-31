# Core Concepts

## Before and After

This comparison shows what eess-ts replaces. Manual AST traversal is verbose, error-prone, and produces poor error messages. The fluent DSL compresses the same logic into a single readable chain while adding code frames, violation context, and CI-friendly output for free.

Without eess-ts, enforcing architecture means manual AST traversal with ts-morph:

```typescript
// WITHOUT eess-ts: 12 lines of manual AST traversal
import { Project, SyntaxKind } from 'ts-morph'

const project = new Project({ tsConfigFilePath: 'tsconfig.json' })
const classes = project
  .getSourceFiles()
  .flatMap((sf) => sf.getClasses())
  .filter((cls) => cls.getExtends()?.getExpression().getText() === 'BaseService')
for (const cls of classes) {
  for (const method of cls.getMethods()) {
    const calls = method.getDescendantsOfKind(SyntaxKind.CallExpression)
    if (calls.some((c) => c.getExpression().getText() === 'parseInt')) {
      throw new Error(`${cls.getName()} calls parseInt`)
    }
  }
}
```

With eess-ts, the same rule is one fluent chain:

```typescript
// WITH eess-ts: 1 chain
classes(p).that().extend('BaseService').should().notContain(call('parseInt')).check()
```

The chain handles filtering, AST traversal, violation collection, code frame generation, and error formatting. You focus on _what_ to enforce, not _how_ to traverse the AST.

## Project

Everything starts with loading a TypeScript project:

```typescript
import { project } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')
```

The project is read by eess's native engine and cached per path. Subsequent calls to `project('tsconfig.json')` return the same instance. This means multiple rules in the same test file share the same loaded project -- no duplicate parsing. eess makes a [ts-morph](https://ts-morph.com/) `Project` only when it needs one, as when your code reads `_project`.

If the project holds a source file that cannot be read (no permission, a name that is not UTF-8, a name in `files` that is not there), no rule can judge the project: each one fails and names the file, the reason and what to do. It is the same for a file only an import reaches.

So does a file that eess cannot read to its end, most often one with a syntax error: what a rule forbids may stand in it, so it is not passed over. The first rule that fails names each such file (ten of them at most), the line and what the parser met there. Mend it. Where a file is broken on purpose, a parser's test data or a template, leave it out with `exclude` in that tsconfig (or take it out of `files`, for which `exclude` does nothing), and import it from no file that stays in the project.

JavaScript is read as TypeScript reads it: with JSX, whatever the file's extension, and with types. Syntax that only Flow has (`{| |}`, a cast `(x: any)`, `import typeof`, `opaque type`, `useState<?string>(null)`) cannot be read: leave such a file out. Nor can a file saved as UTF-16 (save it as UTF-8), or one with `<!--` in its code or `-->` at the start of a line, which a plain script takes for comments and TypeScript does not: the message says what to write. A file that awaits `[]`, `{ … }` or `!a` at its top level needs an import, an export or `export {}` above it.

### Monorepo: `workspace()`

For monorepos with multiple tsconfigs, use `workspace()` to unify the import graph across packages:

```typescript
import { workspace } from '@nielspeter/eess-ts'

const p = workspace([
  'apps/web/tsconfig.json',
  'apps/api/tsconfig.json',
  'packages/shared/tsconfig.json',
])
```

`workspace()` returns a standard `ArchProject` — all entry points and conditions work unchanged. This makes cross-workspace imports visible to `noDeadModules()`, `noUnusedExports()`, and all dependency conditions.

## Entry Points

Each entry point creates a rule builder for a specific kind of element:

| Entry Point       | Operates On                               | Use Case                                                            |
| ----------------- | ----------------------------------------- | ------------------------------------------------------------------- |
| `modules(p)`      | Source files                              | Import/dependency rules                                             |
| `classes(p)`      | Class declarations                        | Inheritance, decorators, methods, body analysis                     |
| `functions(p)`    | Functions, arrow functions, class members | Naming, parameters, body analysis                                   |
| `types(p)`        | Interfaces + type aliases                 | Property types, type safety                                         |
| `slices(p)`       | Groups of files                           | Cycles, layer ordering                                              |
| `calls(p)`        | Call expressions                          | Framework-agnostic route/handler matching                           |
| `jsxElements(p)`  | JSX elements in .tsx/.jsx files           | Design system compliance, accessibility, structural JSX conventions |
| `within(sel)`     | Scoped callbacks                          | Rules inside matched call callbacks                                 |
| `crossProject(p)` | Two key sets                              | Two independently-derived lists must agree                          |

## The Chain

Every rule follows the same pattern:

```
entryPoint(p).that().<predicates>.should().<conditions>.check()
```

Here's how each part works:

1. **`entryPoint(p)`** -- selects what kind of element to check
2. **`.that()`** -- starts the predicate phase (filtering)
3. **`.should()`** -- starts the condition phase (asserting)
4. **`.check()`** -- executes the rule and throws on violations

```typescript
classes(p) // 1. entry point: class declarations
  .that() // 2. start filtering
  .extend('BaseService') // 2. predicate: only classes extending BaseService
  .should() // 3. start asserting
  .notContain(call('parseInt')) // 3. condition: must not call parseInt
  .check() // 4. execute
```

## Predicates

Predicates filter which elements a rule applies to. They go between `.that()` and `.should()`.

### Identity Predicates

Available on all entry points:

| Predicate                 | Description              |
| ------------------------- | ------------------------ |
| `haveNameMatching(re)`    | Name matches a regex     |
| `haveNameStartingWith(s)` | Name starts with string  |
| `haveNameEndingWith(s)`   | Name ends with string    |
| `resideInFile(glob)`      | File path matches glob   |
| `resideInFolder(glob)`    | Folder path matches glob |
| `areExported`             | Element is exported      |
| `areNotExported`          | Element is not exported  |

### How a path glob is matched

A path glob reads a path by its **names**, and matches if any of them does. A path is
named from its **roots**, never by the folders your checkout sits under:

1. from your **tsconfig's directory** — the "project root" — for a project-relative
   glob (`'src/**'`) or a `'**/'`-led one;
2. from your **repository root** (the nearest `.git` or workspace marker above the
   tsconfig) — for a `'**/'`-led glob only;
3. from each root's **parent**, so that the root's own folder name leads — for a
   `'**/'`-led glob only: `'**/clean/**'` selects `/clean/src/ok.ts` in a project
   loaded from `/clean/tsconfig.json`.

The **absolute** path is a name only of a file outside every root the glob reads, and
of every file for an absolute glob. A project built in memory from
`/virtual/tsconfig.json` holds `/src/pages/Home.tsx`, outside its project root, and
`'**/pages/**'` still selects it. In a clone at `~/src/app`, a file is
`lib/x.ts` and `app/lib/x.ts`, never `src/app/lib/x.ts`: `'**/src/**'` does not select it.

| glob                   | matches                                                                     |
| ---------------------- | --------------------------------------------------------------------------- |
| `'src/domain/**'`      | that folder **at the project root** — not a nested `packages/a/src/domain`  |
| `'**/domain/**'`       | a `domain/` **anywhere in the repository** — never in a folder above it     |
| `'**/apps/api/src/**'` | how a monorepo names one package's folder from a rule run in that package   |
| `'/abs/src/**'`        | exactly that absolute path                                                  |
| `'!src/**'`            | every path that `'src/**'` does not match — nothing in the project's `src/` |

**A `!` negates over all the names.** `'!g'` holds for a path where `g` matches none of its
names, so `resideInFolder('!src/**')` selects no file in or under `src/`, wherever the
checkout sits. An import target (`importFrom`, `notImportFrom`, `onlyImportFrom`, `dependOn`)
is named the same way: the path it leads to by these names, and a bare specifier as written. (A package
has one more name, [by its folder](/modules#a-package-by-its-folder), for a glob that names `node_modules`.) A
stylesheet, an image or a file that is gone has such a path too: in `src/ui/button.ts`,
`import './button.css'` leads to `src/ui/button.css`, which `'**/*.css'` and `'src/ui/**'` match.

**Why the repository root is a root.** In a monorepo your rules run against one package's
tsconfig, and `'**/apps/api/src/**'` names segments _above_ it, which the tsconfig-relative
name strips off. `'src/**'` does not read it: a second root would make one spelling name two
directories. If you mean the repository's, write `'**/'`.

Three spellings are deliberately **not** read from either root, because each is a mistake
in both readings and is reported as its own fault rather than quietly made to work:
`'./x/**'`, `'../x/**'` and `'*/x/**'` (a single wildcard segment before the first
literal one — write `'**/x/**'`).

That holds for a glob of an import as well. An import is matched by the path it leads to, so
`notImportFrom('./legacy*')` does not match `import './legacy-api.js'`, though it is written the
same. A rule that would pass for that reason alone fails, and the finding names the import and the
glob to write: `'**/legacy*'`. (An import that leads to no source file is matched by its text too,
so `'./button.css'` does find `import './button.css'`.)

An import leads to a file, so a folder's own path names none: `notImportFrom('src/infra')` finds no
import of what is in `src/infra`. Neither does a scope, `'@acme'`, find an import of `@acme/kit`. A rule
that would pass because of such a glob fails, and the finding says what to write: `'src/infra/**'`,
`'@acme/**'`. (`resideInFolder('src/infra')` does take the folder: a module lies in one.) Nothing is said
where an import may be written as the glob is, and be found: `from 'src/infra'` under a `baseUrl`. Nor is
anything said of `'**/infra'`, which finds `from '@acme/kit/infra'`, and nothing in your own folder
`src/infra`. For that write `'**/infra/**'`.

A `!` in `onlyImportFrom()` takes nothing out of what another glob allows, for an import is allowed where
any one of the globs allows it: `onlyImportFrom('src/**', '!src/infra/**')` would pass over an import from
`src/infra`, and over any other. Such a rule fails, and the finding gives the two steps to write:
`.onlyImportFrom('src/**').andShould().notImportFrom('src/infra/**')`. The second forbids all of that folder.
To allow its index, write `.onlyImportFrom('!src/infra/**', 'src/infra/index.ts')` in its place: a `!` alone
does what it says, and so does one with exceptions to it.

This is told only where another glob ends in `/**` and stands above the `!`, and where both are made of plain
names, `*` and `**` between the slashes, and at most one `{a,b}`. The `!` may have a `*` beside letters too:
`'**', '!**/*.test.ts'` is told. `'**', '!**/*.{test,spec}.ts'` finds nothing either, and is not.

Two more forms find less than they read as, and say nothing. `'!src/infra/**', '!src/old/**'` allows everything
between them: write `.notImportFrom('src/infra/**', 'src/old/**')`. `'src/shared/**', '!src/infra/**'` finds an
import from `src/infra`, and passes over one from anywhere else: to allow `src/shared` alone, write
`'src/shared/**'` alone.

`onlyBeImportedVia()` reads its globs in the same way, of the files that import a module, and fails in the same
case. There each `!` has a step of its own:
`.onlyBeImportedVia('src/**').andShould().onlyBeImportedVia('!src/old/**')`. Nor is a folder's own path the path
of a file that imports: `onlyBeImportedVia('!src/old')` would let every importer in. It fails, and `'!old'` and
`'!**/old'` do too where they name a folder that is there. Write `'!src/old/**'`.

`dependOn()` is met by an import that any one of its globs matches, so any import at all would meet
`dependOn('src/log/**', '!src/log/old/**')`, and it would find only a module that imports nothing. It fails in the
same case. Write two steps:
`.satisfy(dependOn('src/log/**')).andShould().notImportFrom('src/log/old/**')`. They also find a module that
imports both.

A selection reads its globs so too: `.that().notImportFrom('src/infra/**', '!src/infra/pub.ts')` would leave out
each module that imports anything, and it fails. Write
`.that().satisfy(or(predicateNotImportFrom('src/infra/**'), importFrom('src/infra/pub.ts')))`. It also selects a
module that imports both. In both words a `!` alone, or one with exceptions to it, is right as it is:
`dependOn('!src/log/**', 'src/log/index.ts')`. With a folder's own path, `dependOn('!src/log')`, any import would
pass, so that fails too, and the finding gives `'!src/log/**'`.

**One case has no working anywhere-glob.** `**` does not cross a segment that begins with a
dot, so `'**/*.ts'` never reaches `.storybook/main.ts` inside your project. Name the segment
literally: `'.storybook/**'` works, because a project-relative glob is matched from the root,
where the dot is ordinary text. A dot-segment in the path the project sits under (a worktree
manager's layout, a cache directory, some CI workspaces) decides nothing: it is no name.

### Several globs in braces

Braces with a comma in them write several globs as one, and the glob finds what each of them finds by itself:

| glob                         | is                                     |
| ---------------------------- | -------------------------------------- |
| `'src/{infra,old}/**'`       | `'src/infra/**'` and `'src/old/**'`    |
| `'{src/infra/**,**/old/**}'` | `'src/infra/**'` and `'**/old/**'`     |
| `'{zod/**,pg/**}'`           | `'zod/**'` and `'pg/**'`, in an import |

So each may begin in its own way: with a name, with `**/`, or as an absolute path. With a `!` before the
braces the glob finds what none of them does.

One whose text can match no path in any project, as `'./src/old/**'` in `'{src/infra/**,./src/old/**}'`, fails
a selection, `inFolder()` of a detector and `strictBoundaries()`, as it does by itself. One that names a folder
that is not there is not told where another finds something.

Braces may stand in braces, and one glob may make 256 so: one that makes more is refused with their number.
`{a}` is a name, as no comma is in it, and `{1..3}` is `1`, `2` or `3`.

### Which files a folder glob selects

`resideInFolder(glob)` is asked of the folder a file lies in, and a glob that closes in `/**` holds for
the folder it names and for every folder below it:

| glob                 | selects, under `src/core/http/` and `src/core/db/`            |
| -------------------- | ------------------------------------------------------------- |
| `'src/core/http/**'` | the files in `http`, directly and at any depth                |
| `'src/core/*/**'`    | the files in each folder of `core`, directly and at any depth |
| `'src/core/*'`       | the files directly in each folder of `core`, and none deeper  |
| `'src/core/**'`      | those, and the files directly in `core`                       |

An exclusion reads the same: `not(resideInFolder('src/core/*/**'))` and
`resideInFolder('!src/core/*/**')` leave out every file that `resideInFolder('src/core/*/**')` selects.
To name files by their own path, `'src/core/http/**/*.ts'`, use `resideInFile`.

### A folder whose name holds glob characters

A glob is a pattern, and some folder names are written in characters a pattern reads as
syntax. A Next.js App Router project is full of them: route groups `(staff)`, dynamic routes
`[...rest]` and `[[...opt]]`, intercepting routes `(.)photo`. Written as they are, they name
another path: `'src/app/(staff)/**'` reads `(staff)` as a group and asks for
`src/app/staff/…`.

Escape the name, with a `\` before each such character (two in a JavaScript string) or with
each in a class of its own:

| the folder           | write                                                      |
| -------------------- | ---------------------------------------------------------- |
| `src/app/(staff)`    | `'src/app/\\(staff\\)/**'` or `'src/app/[(]staff[)]/**'`   |
| `src/app/[...rest]`  | `'src/app/\\[...rest\\]/**'`                               |
| `src/app/[[...opt]]` | `'src/app/\\[\\[...opt\\]\\]/**'`                          |
| `src/app/(.)photo`   | `'src/app/\\(.\\)photo/**'` or `'src/app/[(].[)]photo/**'` |
| `src/app/{a,b}`      | `'src/app/\\{a\\,b\\}/**'`                                 |

```typescript
modules(p)
  .that()
  .resideInFolder('src/app/\\(shop\\)/**')
  .should()
  .notImportFrom('src/app/\\(staff\\)/**')
  .check()
```

A glob that is written like a folder that exists, and does not match it, fails its rule, and the
finding names the folder and what to write. This holds for a selector that matches nothing
(`resideInFolder`), for an import condition (`notImportFrom`, `notImportFromWithOptions`,
`onlyImportFrom`, `onlyHaveTypeImportsFrom`, `dependOn`, `onlyBeImportedVia`), for the import
predicates (`importFrom`, `notImportFrom`), and for a slice of `assignedFrom` or a layer of
`layeredArchitecture` and `crossLayer`. A glob over a folder that is not there is left alone:
"nothing imports `src/legacy/**`" stays sayable after the folder is deleted. If you mean the
pattern although a folder of that very name exists, write one glob for each path it stands for:
`'src/a/**', 'src/b/**'` for `'src/{a,b}/**'`.

An import is compared by the name the module writes as well, so a glob over an alias is caught
too: `'@/app/(staff)/**'` fails its rule once a module the rule examines imports
`@/app/(staff)/layout`, and the finding gives that import's file and line.

Each glob of a selection is asked by itself: one of `or(resideInFolder(…), resideInFolder(…))`, or of
several `inFolder(…)` calls of a smells detector, fails its rule although another matches.

Braces or a group around such names are not caught: `'src/app/{(staff),(admin)}/**'` matches
neither folder and passes. Write one glob for each folder, with the name escaped.

`slices(p).matching(…)` takes no escaped name: match that level with `*`, as `'src/app/*'` does.

Two names need no escaping, because the pattern happens to match them: `[slug]` and `@slot`.
`'src/app/[slug]/**'` is also a character class, so it matches `src/app/s/…` too; escape it
where that matters.

### Type-Specific Predicates

Each entry point adds its own predicates. See the dedicated pages: [Classes](/classes), [Functions](/functions), [Types](/types), [Modules](/modules), [Calls](/calls), [JSX Elements](/jsx).

### Combining Predicates

Chain predicates with `.and()`:

```typescript
classes(p).that().extend('BaseRepository').and().resideInFolder('**/repositories/**').should()
// ...
```

Use combinators for complex logic:

<!-- eess-docs-code-skip: illustrative — truncated `.should(). /* ... */` pseudo-code, and references `classes`/`extend`/`p` from earlier fences -->

```typescript
import { and, or, not } from '@nielspeter/eess-ts'

const myPredicate = or(extend('BaseService'), extend('BaseRepository'))
classes(p).that().satisfy(myPredicate).should(). /* ... */
```

## Conditions

Conditions assert what must be true about the filtered elements. They go between `.should()` and `.check()`.

### Structural Conditions

| Condition              | Description                                  |
| ---------------------- | -------------------------------------------- |
| `notExist()`           | No elements should match the predicates      |
| `beExported()`         | All matched elements should be exported      |
| `haveNameMatching(re)` | All matched elements should match the regex  |
| `resideInFolder(glob)` | All matched elements should be in the folder |
| `resideInFile(glob)`   | All matched elements should be in the file   |

### Chaining Conditions

Use `.andShould()` for multiple conditions on the same selection:

```typescript
classes(p)
  .that()
  .extend('BaseRepository')
  .should()
  .beExported()
  .andShould()
  .notContain(call('parseInt'))
  .check()
```

## Named Selections

Save a `.that()` chain and reuse it across rules:

```typescript
const repositories = classes(p).that().extend('BaseRepository')

// Multiple rules on the same selection
repositories.should().notContain(call('parseInt')).check()
repositories.should().notContain(newExpr('Error')).check()
repositories.should().beExported().check()
```

## Enforcement Model

| Method                 | Behavior                              |
| ---------------------- | ------------------------------------- |
| `.check()`             | Fail on any violation                 |
| `.warn()`              | Log violations, don't fail            |
| `.check({ baseline })` | Fail only on new violations           |
| `.excluding(...)`      | Permanently suppress named violations |

## `.check()` vs `.warn()`

- **`.check()`** -- throws `ArchRuleError` on violations (test fails, CI blocks)
- **`.warn()`** -- logs violations to stderr (test passes, advisory only)

```typescript
// Hard rule: blocks CI
classes(p).that().extend('BaseRepository').should().notContain(call('parseInt')).check()

// Soft rule: advisory
classes(p).that().haveDecorator('Deprecated').should().notExist().warn()
```

## `.excluding()`

Permanently suppress specific violations while keeping the rule enforced for everything else:

```typescript
classes(p)
  .that()
  .extend('BaseRepository')
  .should()
  .notContain(call('parseInt'))
  .excluding('LegacyRepo', /Compat$/)
  .check()
```

Exclusions that suppress every violation the rule found fail it, unless the rule declares
`.expectAllExcluded()` after them: an allow-list rule, whose every current finding is an accepted
exception. A violation no exclusion matches still fails the rule. So does an exclusion that matches no
violation: take it out of the list with the fix, or, where only some projects have the violation, declare
it with the reason, `silent('LegacyRepo', 'only the api has one')`.

See [Violation Reporting](/violation-reporting#excluding-intentional-violations) for full details including inline exclusion comments.

## Rule Metadata

Attach context to any rule with `.rule()`:

```typescript
classes(p)
  .that()
  .extend('BaseRepository')
  .should()
  .notContain(call('parseInt'))
  .rule({
    id: 'repo/no-parseint',
    because: 'BaseRepository provides extractCount() which handles type coercion safely',
    suggestion: 'Replace parseInt(x, 10) with this.extractCount(result)',
    docs: 'https://example.com/adr/011',
  })
  .check()
```

All fields are optional. When present, they appear in violation output.

## Composing with Combinators

The `and()`, `or()`, and `not()` combinators work on both predicates and conditions:

```typescript
import { and, or, not, extend, implement, haveDecorator } from '@nielspeter/eess-ts'

// Predicate combinators
const isService = or(extend('BaseService'), implement('IService'))
const isNotDeprecated = not(haveDecorator('Deprecated'))

classes(p).that().satisfy(and(isService, isNotDeprecated)).should().beExported().check()
```

## Baseline Mode

Adopt rules in existing codebases without fixing every pre-existing violation:

```typescript
import { withBaseline } from '@nielspeter/eess-ts'

const baseline = withBaseline('arch-baseline.json')

// Only NEW violations fail -- existing ones are recorded in the baseline
classes(p).that().extend('BaseRepository').should().notContain(call('parseInt')).check({ baseline })
```

Generate a baseline — **prefer the CLI**, which gates each rule file:

```bash
eess-ts baseline arch.rules.ts
```

The programmatic route exists and still works:

```typescript
import { collectViolations, generateBaseline } from '@nielspeter/eess-ts'

const violations = collectViolations(rule1, rule2, rule3)
generateBaseline(violations, 'arch-baseline.json')
```

Where something could not be judged, as when a source file is half written, `eess-ts baseline`
exits 1 and does not write a file that would lose entries: they may be missing for that alone.
It says so, and names what to fix.

A rule that could not judge (its selector matched nothing, or an instrument of
its own failed) is nothing a baseline can accept. `generateBaseline` writes the
file for every other finding, then prints each of these configuration findings
to stderr and returns them as `refused`. It does not fail the script, where
`eess-ts baseline` exits 1, so a script that should stop says so:

```typescript
const { refused } = generateBaseline(violations, 'arch-baseline.json')
if (refused) process.exitCode = 1
```

Fix what each one names, and run it again. Until then `eess-ts check --baseline`
fails on it: no baseline can accept it.

::: warning This route bypasses the evidence gate
`collectViolations` is typed to accept a bare array and hands on the findings
without their evidence, so a builder of your own that examined nothing and
returns an empty list leaves no trace in the baseline — the verdict [ADR-014](../adr/014-the-emitter-refuses-a-verdict-without-evidence.md)
exists to refuse. `eess-ts baseline` gates per rule file and refuses instead.
Closing the helper is a public-API decision, not a wiring one; it is tracked as
[proposal 011](../work/proposals/011-core-name-the-evidence-gate.md) ask C.
:::

## Diff-Aware Mode

Only report violations in files changed in the current PR:

```typescript
import { diffAware } from '@nielspeter/eess-ts'

classes(p)
  .should()
  .notContain(call('eval'))
  .check({ diff: diffAware('main') })
```

## Next Steps

- [Module Rules](/modules) -- import and dependency enforcement
- [Class Rules](/classes) -- inheritance, decorators, body analysis
- [Function Rules](/functions) -- naming, parameters, async enforcement
- [Type Rules](/types) -- property types, type matchers
- [Body Analysis](/body-analysis) -- the signature feature
