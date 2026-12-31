# Module Rules

The `modules()` entry point operates on source files. Use it for import and dependency rules.

## When to Use

- Enforce layer boundaries (domain must not import from infrastructure)
- Restrict which modules can depend on which
- Enforce type-only imports for certain paths
- Check that specific modules export expected symbols

## Basic Usage

```typescript
import { project, modules } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')

modules(p)
  .that()
  .resideInFolder('**/domain/**')
  .should()
  .onlyImportFrom('**/domain/**', '**/shared/**')
  .check()
```

## Available Predicates

All identity predicates (`haveNameMatching`, `resideInFolder`, `areExported`, etc.) work on modules. In addition, module-specific predicates let you filter by import relationships and exported symbols. Use these in the `.that()` clause to narrow down which modules the rule applies to.

| Predicate                 | Description                                         | Example                                   |
| ------------------------- | --------------------------------------------------- | ----------------------------------------- |
| `importFrom(glob)`        | Module imports from files matching the glob         | `.that().importFrom('**/database/**')`    |
| `notImportFrom(glob)`     | Module does not import from files matching the glob | `.that().notImportFrom('**/legacy/**')`   |
| `exportSymbolNamed(name)` | Module exports a symbol with the given name         | `.that().exportSymbolNamed('handler')`    |
| `havePathMatching(re)`    | Module file path matches a regex                    | `.that().havePathMatching(/\.service\./)` |

## Available Conditions

Conditions define what the matched modules must (or must not) do. These go in the `.should()` clause and are checked against every module that passed the predicate filter. Use them to enforce import boundaries, restrict allowed dependencies, and require type-only imports where runtime coupling is undesirable.

| Condition                       | Description                                                       | Example                                             |
| ------------------------------- | ----------------------------------------------------------------- | --------------------------------------------------- |
| `onlyImportFrom(...globs)`      | Module may only import from the listed paths                      | `.should().onlyImportFrom('**/domain/**')`          |
| `notImportFrom(...globs)`       | Module must not import from the listed paths                      | `.should().notImportFrom('**/controllers/**')`      |
| `dependOn(...globs)`            | Module must import from at least one path matching a glob         | `.should().satisfy(dependOn('**/logging/**'))`      |
| `onlyHaveTypeImportsFrom(glob)` | Imports from matching paths must use `import type`                | `.should().onlyHaveTypeImportsFrom('**/models/**')` |
| `notHaveAliasedImports()`       | No named import may use an alias (`import { x as y }`)            | `.should().notHaveAliasedImports()`                 |
| `notHaveDefaultExport()`        | Module must not have a default export                             | `.should().notHaveDefaultExport()`                  |
| `haveDefaultExport()`           | Module must have a default export                                 | `.should().haveDefaultExport()`                     |
| `haveMaxExports(n)`             | Module must have at most n named exports                          | `.should().haveMaxExports(10)`                      |
| `onlyBeImportedVia(...globs)`   | All importers must match at least one glob (barrel enforcement)   | `.should().onlyBeImportedVia('**/index.ts')`        |
| `beImported()`                  | Module must be imported by at least one other file                | `.should().beImported()`                            |
| `haveNoUnusedExports()`         | Every named export must be referenced elsewhere                   | `.should().haveNoUnusedExports()`                   |
| `contain(matcher, options?)`    | Module must contain at least one match for the expression matcher | `.should().contain(call('validate'))`               |
| `notContain(matcher, options?)` | Module must not contain any match for the expression matcher      | `.should().notContain(call('eval'))`                |

### A package, and a module of Node's own

An import of a package, or of a module of Node's own, is matched by its name as the file writes it. The name is a glob like any other, so it says nothing of what is below it:

| the glob                | finds                                                                                      |
| ----------------------- | ------------------------------------------------------------------------------------------ |
| `'knex'`                | `from 'knex'`, and not `from 'knex/lib/client'`                                            |
| `'knex/**'`             | both                                                                                       |
| `'fs'`, `'node:fs'`     | each finds `from 'fs'` and `from 'node:fs'`, which are one module, and not `'fs/promises'` |
| `'**/events/**'`        | your folder `src/events`, and `from 'events'`; not `from 'node:events'`                    |
| `'fs/**'`               | `fs` and `fs/promises`, by both names                                                      |
| `'node:*', 'node:*/**'` | every module of Node's own, also where the file writes `from 'fs'`                         |

So a rule that a folder reads no files is `notImportFrom('fs/**')`. Node has some modules with the prefix alone: `node:test`, `node:sqlite`, `node:sea`. There `'test'` is a package, and `'node:test'` is Node's. A name that an alias or a `baseUrl` leads to a file of your project (`constants`, `events`) is that file, and not Node's module.

A folder of your project may have the name of such a module. The name that a file does not write is asked only of a glob that begins with a module's name, in letters or as a pattern: `fs`, `node:fs`, `fs/**`, `node:*`, `{fs,path}`, each also after a `!`. `'**/events/**'`, `'**/events'` and `'./events/**'` are paths, and a ban on your folder `src/events` does not find `from 'node:events'`. With a slash after it, `'events/**'` is a path too where your project has one that begins so: a folder `events` at its root or in `baseUrl`, or a key of `paths`. In braces, each half counts by itself. To forbid the module there, write `'node:events'`.

#### A package by its folder

Write a package by its name, as above: `'zod'` for the package itself, `'zod/**'` for that and for all that is in it. The name finds each import, whether the package is installed or not, and whether it has types or none. A package has a folder too, and a glob that names `node_modules` finds an import by it:

| the glob                      | finds                                                                                            |
| ----------------------------- | ------------------------------------------------------------------------------------------------ |
| `'**/node_modules/zod/**'`    | an import of `zod`, where it is installed                                                        |
| `'node_modules/zod/**'`       | the same                                                                                         |
| `'**/node_modules/@acme/**'`  | each installed package of the scope                                                              |
| `'**/node_modules/**'`        | every installed package; in `onlyImportFrom()` it lets them all in, and no module of Node's own  |
| `'**/node_modules/zod/v4/**'` | an import whose file lies there: the file with the types, or the name where the package has none |
| `'**/node_modules/@types/**'` | an import whose types are in a package of their own                                              |

It is the package that the file imports, and not where a package manager puts the files: in your project's folder, at the root of the repository or in pnpm's store. The types of `express` are in `@types/express`, and `'**/node_modules/express/**'` finds `from 'express'`. No other glob is asked of this name: `'*/zod/**'` is a folder of yours.

It does not find

- an import of a package that is not installed. `'zod/**'` does;
- a package of your own workspace. `node_modules` has a link to it, and an import leads to its source. Write `'@acme/core/**'`, or the folder, `'packages/core/**'`;
- a name that `paths` in your tsconfig leads elsewhere: to a JavaScript file of a package, or to types that you wrote yourself. Write the name.

[`doctor`](/cli#doctor-—-diagnose-rules) tells you of the first two, and what to write.

#### npm's `buffer`, and Node's

Code for a browser may use npm's `buffer` or `events`, and a bundler takes the package. So where the nearest `package.json` asks for a package of that name, `from 'buffer'` is the package, and `'node:*'` and `'node:buffer'` pass it. `from 'node:buffer'` is always Node's, and so is `from 'buffer'` where the package is only installed because another one needs it. A ban on `'buffer'` finds both.

#### To have the prefix written

`notImportFrom('fs')` finds the file that writes `node:fs` too, so it cannot say how the name is to be written. A condition of your own over the text of an `import` or an `export … from` can:

```typescript
import { isBuiltin } from 'node:module'
import { createViolation, defineCondition, modules, project } from '@nielspeter/eess-ts'
import type { SourceFile } from 'ts-morph'

const p = project('tsconfig.json')

const writeThePrefix = defineCondition<SourceFile>(
  'write a module of Node with "node:"',
  (files, context) =>
    files.flatMap((file) =>
      [...file.getImportDeclarations(), ...file.getExportDeclarations()].flatMap((found) => {
        const name = found.getModuleSpecifierValue()
        if (name === undefined || name.startsWith('node:') || !isBuiltin(name)) return []
        const message = `${file.getBaseName()} writes "${name}": write "node:${name}"`
        return [createViolation(found, message, context)]
      }),
    ),
)

modules(p).should().satisfy(writeThePrefix).check()
```

## Real-World Examples

### Domain Layer Isolation

```typescript
modules(p)
  .that()
  .resideInFolder('**/domain/**')
  .should()
  .onlyImportFrom('**/domain/**', '**/shared/**')
  .rule({
    id: 'layer/domain-isolation',
    because: 'Domain must be independent of infrastructure for testability',
    suggestion: 'Move the import to a service that bridges domain and infrastructure',
  })
  .check()
```

### No Framework Imports in Domain

```typescript
modules(p)
  .that()
  .resideInFolder('**/domain/**')
  .should()
  .notImportFrom('express/**')
  .because('domain entities must be framework-independent')
  .check()
```

### Allow Type Imports Across Layers

Type-only imports (`import type { X }`) are erased at compile time and create no runtime dependency. Use `ignoreTypeImports` to allow type-sharing while forbidding runtime imports:

```typescript
// No runtime imports from infra, but type imports are OK
modules(p)
  .that()
  .resideInFolder('**/domain/**')
  .should()
  .notImportFromWithOptions(['**/infra/**'], { ignoreTypeImports: true })
  .because('domain may reference infra types for DI, but not runtime code')
  .check()
```

Given an empty list, `notImportFrom()` and `onlyHaveTypeImportsFrom()` forbid nothing, and the rule fails: [a rule must assert something](/violation-reporting#a-rule-must-assert-something).

**Relationship with `onlyHaveTypeImportsFrom`:**

- `onlyHaveTypeImportsFrom('**/infra/**')` — imports from infra MUST use `import type`
- `notImportFromWithOptions(['**/infra/**'], { ignoreTypeImports: true })` — no runtime imports from infra (type imports allowed)

### Application Layer Depends Only on Domain

```typescript
modules(p)
  .that()
  .resideInFolder('**/application/**')
  .should()
  .onlyImportFrom('**/application/**', '**/domain/**', '**/shared/**')
  .because('use cases depend on domain, not on infrastructure')
  .check()
```

### Repositories Must Not Import Controllers

```typescript
modules(p)
  .that()
  .resideInFolder('**/repositories/**')
  .should()
  .notImportFrom('**/controllers/**')
  .rule({
    id: 'layer/repo-no-controllers',
    because: 'Repositories are inner layer -- they must not depend on the HTTP layer',
  })
  .check()
```

### What a Module Loads

`notImportFrom()` asks what a module imports itself. What those modules import in turn it does not follow, so a rule about one file passes over a way through another:

```typescript
// src/cli.ts:    import { totals } from './totals.js'
// src/totals.ts: import { DatabaseSync } from 'node:sqlite'

// passes: src/cli.ts does not import node:sqlite itself
modules(p).that().resideInFile('src/cli.ts').should().notImportFrom('node:sqlite').check()

// finds the import in src/totals.ts
modules(p).that().resideInFolder('src/**').should().notImportFrom('node:sqlite').check()
```

**Select every module that may stand between**, as the second rule does. If no module of `src/` imports `node:sqlite`, none of them loads it by way of another. A module that you leave out, because it is the one that may, is a way that the rule does not see.

**In a Next.js project**, put `import 'server-only'` in a file that only the server may load. If a Client Component imports that file, [the build fails](https://nextjs.org/docs/app/getting-started/server-and-client-components#preventing-environment-poisoning).

### A Folder That Is Not There Yet, or No Longer

`notImportFrom('src/legacy/**')` passes where there is no `src/legacy`, and it passes in the same way where the name is misspelt. `.expectMissing()` says that nothing is there and that you mean it:

```typescript
modules(p)
  .should()
  .notImportFrom('src/legacy/**')
  .expectMissing('src/legacy/**') // deleted in March; it is not to come back
  .because('the legacy module was replaced')
  .check()
```

Write the glob as the rule has it. The declaration turns nothing off: an import of `src/legacy` is found all the same. What it adds is that the rule fails, with a finding that no comment and no baseline takes away, where the declaration is wrong:

- **stale**: the rule names no such glob;
- **expired**: a file that the project reads is there now, or an import leads there. Take the declaration out. It has expired too where your glob names a folder that is there and nothing in it, `**/infra` or `src/inf*`: write `**/infra/**`;
- **written from another folder**: `src/legacy/db.ts` is there, and the rule and the declaration say `legacy/**`, as an import in `src` would. A glob is read from the project's folder, so the ban reaches none of it. Write `src/legacy/**` in the rule and take the declaration out. In a package's own project, `packages/a/src/legacy/**` is written from the repository's folder: write `src/legacy/**`, or `**/packages/a/src/legacy/**`. If another folder of that name may be there, say so with `{ not: 'src/legacy/**' }`, or `{ not: '**/legacy/**' }` for any of them;
- **a near name**: `src/infra` is there, and the rule and the declaration say `src/infar/**`. Correct the rule. If your glob is right as it is, say that the other is something else:

```typescript
modules(p)
  .should()
  .notImportFrom('src/v1/**')
  .expectMissing('src/v1/**', { not: 'src/v2' }) // or a list: { not: ['src/v2', 'src/v3'] }
  .check()
```

A package is not declared: `.expectMissing('knex')` is refused, because a ban on a package is never taken for a mistake, installed or not.

It is asked of the files that the project reads and of what they import, never of the disk, so it says the same in every checkout of the same files. For a folder that a build makes under your `include`, run the build before the rules, in a fresh clone too: with the files the declaration has expired, and without them the ban names nothing. A glob of `onlyHaveTypeImportsFrom()` is declared in the same way, and so is [a layer](/slices#a-layer-with-no-files-yet).

A run lists what the rules that a rule file exports declare, so that a pass that rests on a declaration is told from a plain one. A rule that ends in `.check()` in that file is judged as the file is read, and is not in the list:

```
✓ eess-ts — 12 rules across 1 file · 0 failing (1.20s)
  the rules declare missing: `src/legacy/**` (`layers/no-legacy`)
```

In `--format json` it is one of the document's `notes`, and in `rules` the rule has an entry with `declaredMissing`. In a test, it is `declaredMissing` on what `violations()` answers.

A glob that nothing meets and that no rule declares is told by [`eess-ts doctor`](/cli#doctor-—-diagnose-rules), not by `check`. Run it when you write a ban, and when you move a folder.

Some mistakes neither of them can tell:

- **A wrong name with nothing close to it.** Your folder is `src/store` and you ban `src/persistence/**`. `doctor` says that nothing is there; declare it, and it is quiet for good. Before you declare, find the file that the rule's reason is about.
- **A slip in the first folder.** `scr/infra/**` may be a path in a package named `scr`, so it is not asked. Write `**/src/infra/**`, which is asked as a path.
- **A name that eess does not look into.** `**/out/**`, where `**/output/**` was meant, is not told. Write the path to it, `packages/app/out/**`: then its first part is asked.
- **A folder that a build makes.** Where it was built the project reads it, and a declaration has expired; in a fresh clone it is dead without one. Build first, then run the rules.
- **A folder left over on your machine** makes a ban look alive. A fresh clone in CI has none, so what CI says counts.

A preset or a rule file that runs over several projects cannot have one fixed declaration for them all. Take the list as an argument, and hand it on: `.expectMissing(...missing)`.

### Required Dependencies

```typescript
// Every service must import from the logging package
modules(p)
  .that()
  .resideInFolder('**/services/**')
  .should()
  .satisfy(dependOn('**/logging/**'))
  .because('services must use structured logging')
  .check()

// Server entry point must depend on security middleware
modules(p)
  .that()
  .resideInFile('**/server.ts')
  .should()
  .satisfy(dependOn('**/security-middleware/**'))
  .because('server must initialize security before handling requests')
  .check()
```

`dependOn()` completes the import-condition family: `onlyImportFrom` (all imports must match), `notImportFrom` (no imports may match), `dependOn` (at least one import must match). Like the others, it supports `{ ignoreTypeImports: true }` to exclude type-only imports. All three read `import`, `export … from`, `await import('…')` and a type written as `import('…').Y`; none of them reads `require()`.

What brings in a type alone counts for `onlyImportFrom` and `notImportFrom`, whichever of these it is written as. For `dependOn` it counts as `import type` only: `export type … from` and `import('…').Y` load nothing, so they do not meet it. With `{ ignoreTypeImports: true }` it counts for none of the three.

### Type-Only Imports from Domain

```typescript
modules(p)
  .that()
  .resideInFolder('**/services/**')
  .should()
  .onlyHaveTypeImportsFrom('**/domain/**')
  .because('services should depend on domain interfaces, not implementations')
  .check()
```

## Standard Rules

Standard rules are pre-packaged conditions for common dependency patterns, so you do not have to write them from scratch. They are composable with `.satisfy()` and cover the most frequent layer-boundary constraints. Reach for these when your rule maps cleanly to "only depend on X" or "must not depend on Y."

```typescript
import { onlyDependOn, mustNotDependOn, typeOnlyFrom } from '@nielspeter/eess-ts/rules/dependencies'

modules(p)
  .that()
  .resideInFolder('**/domain/**')
  .should()
  .satisfy(onlyDependOn('**/domain/**', '**/shared/**'))
  .check()

modules(p)
  .that()
  .resideInFolder('**/domain/**')
  .should()
  .satisfy(mustNotDependOn('**/infrastructure/**'))
  .check()
```

## Monorepo Setup

In a monorepo, use `workspace()` instead of `project()` to unify the import graph across packages. This makes cross-workspace imports visible to all module conditions:

```typescript
import { workspace, modules, noUnusedExports } from '@nielspeter/eess-ts'

const p = workspace([
  'apps/web/tsconfig.json',
  'apps/api/tsconfig.json',
  'packages/shared/tsconfig.json',
])

// Shared package has no unused exports (cross-workspace aware)
modules(p)
  .that()
  .resideInFolder('**/packages/shared/src/**')
  .should()
  .satisfy(noUnusedExports())
  .check()
```

## Combining with Other Entry Points

Use `modules()` for import rules and `classes()` for body analysis on the same codebase:

```typescript
const p = project('tsconfig.json')

// Import-level: domain isolation
modules(p)
  .that()
  .resideInFolder('**/domain/**')
  .should()
  .onlyImportFrom('**/domain/**', '**/shared/**')
  .check()

// Body-level: no raw Error in domain services
classes(p).that().resideInFolder('**/domain/**').should().notContain(newExpr('Error')).check()
```
