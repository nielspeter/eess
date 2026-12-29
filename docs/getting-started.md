# Getting Started

## Prerequisites

- **Node.js** >= 24
- **Linux** on x64 or arm64 with glibc, or **macOS** on arm64: the platforms eess's native library
  ships for (see [The native library](#the-native-library))
- A TypeScript project with a `tsconfig.json`
- A test runner: [vitest](https://vitest.dev/) (recommended) or [jest](https://jestjs.io/)

## Installation

```bash
npm install -D @nielspeter/eess-ts
```

> `eess-ts` is the TypeScript dialect, evolved from ts-archunit's engine. Install `@nielspeter/eess-ts`.
>
> Coming from `@nielspeter/ts-archunit`? See
> [Migrating from ts-archunit](./migrating-from-ts-archunit.md) — most projects
> change one import line, but four things do change and one is silent.

## The native library

Every rule of every eess package is judged by eess's native engine, a compiled library. You do not
install it by hand: `@nielspeter/eess`, which every dialect depends on, depends on
`@nielspeter/eess-binding`, and that package carries the library for your platform in an optional
dependency.

| platform                       | the package that holds the library         |
| ------------------------------ | ------------------------------------------ |
| Linux on x64, glibc            | `@nielspeter/eess-binding-linux-x64-gnu`   |
| Linux on arm64, glibc          | `@nielspeter/eess-binding-linux-arm64-gnu` |
| macOS on arm64 (Apple silicon) | `@nielspeter/eess-binding-darwin-arm64`    |

Your package manager installs the one for the platform it runs on and skips the others. Two
installs end up without it:

- **another platform**: Windows, macOS on Intel, or Linux with musl (Alpine). The release ships no
  library for them. In CI, use a glibc image (`node:24`, `node:24-slim`) in place of an Alpine one.
- **optional dependencies left out**: `npm ci --omit=optional`, `npm install --no-optional`, or
  another package manager's equivalent. Install again with optional dependencies, on the platform
  that runs the checks.

There is no fallback: no JavaScript engine judges a rule in the library's place, so no rule passes
without being judged. Where the library does not load, every rule fails with an `ArchConfigError`
that names the platform it found and why:

```text
ArchConfigError: eess-native found no native library it can use (no-binary-for-this-platform): win32-x64-msvc: the release ships no library for this platform, only for linux-x64-gnu, linux-arm64-gnu, darwin-arm64
eess judges rules only with its native library, and no library it can use loaded here.
@nielspeter/eess-binding installs it, as an optional dependency, for Linux on x64 and arm64 (glibc) and macOS on arm64.
Install on one of those platforms with optional dependencies (not --omit=optional or --no-optional).
See "The native library" in Getting Started: https://nielspeter.github.io/eess/getting-started#the-native-library
```

On a platform the release ships, the first line says the package is not installed or did not load
instead (`linux-x64-gnu: the library's package @nielspeter/eess-binding-linux-x64-gnu is not
installed or did not load (…)`). On the command line (`eess-ts`, `eess-mermaid`) the same lines
follow `Error: `, on stderr, and the run exits 1, as for any configuration error. To check an install without running a rule (under pnpm, run it
in `node_modules/@nielspeter/eess`):

```bash
node -e "const b = require('@nielspeter/eess-binding'); console.log(b.available ? 'library loaded' : b.why)"
```

## Quick Start with Presets

The fastest way to add architecture rules. One function call enforces an entire architecture pattern:

```typescript
import { describe, it } from 'vitest'
import { project } from '@nielspeter/eess-ts'
import { layeredArchitecture } from '@nielspeter/eess-ts/presets'

const p = project('tsconfig.json')

describe('Architecture', () => {
  it('enforces layered architecture', () => {
    layeredArchitecture(p, {
      layers: {
        routes: 'src/routes/**',
        services: 'src/services/**',
        repositories: 'src/repositories/**',
      },
      shared: ['src/shared/**'],
      strict: true,
    })
  })
})
```

This generates 5 coordinated rules: layer ordering, cycle detection, innermost isolation, type-import enforcement, and package restrictions. See [Architecture Presets](/presets) for the full API.

## Your First Custom Rule

For project-specific constraints, use the fluent API directly:

```typescript
import { describe, it } from 'vitest'
import { project, modules } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')

describe('Architecture Rules', () => {
  it('domain must not import from infrastructure', () => {
    modules(p)
      .that()
      .resideInFolder('**/domain/**')
      .should()
      .onlyImportFrom('**/domain/**', '**/shared/**')
      .because('Domain must be independent of infrastructure')
      .check()
  })
})
```

## Running It

```bash
npx vitest run arch.test.ts
```

That's it. Architecture rules are regular tests. They run alongside your unit tests.

## What Happens When a Rule Fails

When a module in `domain/` imports from `infrastructure/`, you see:

```
Architecture Violation [1 of 1]

  Rule: Modules in '**/domain/**' should only import from '**/domain/**', '**/shared/**'

  src/domain/order.service.ts:3 — order.service.ts

  Why: Domain must be independent of infrastructure

    2 | import { OrderEntity } from './order.entity'
  > 3 | import { db } from '../infrastructure/database'
    4 | import { validate } from '../shared/validation'
```

The test fails, your CI blocks the PR, the violation is caught before code review.

## Adding Rich Metadata

Every rule can include context about why it exists and how to fix it:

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
    docs: 'https://example.com/adr/clean-architecture',
  })
  .check()
```

## Monorepo Setup

In a monorepo with multiple workspaces, use `workspace()` instead of `project()` to unify the import graph across packages. This makes cross-workspace imports visible to `noDeadModules()`, `noUnusedExports()`, and all other conditions.

```typescript
import { describe, it } from 'vitest'
import { workspace, modules, noUnusedExports } from '@nielspeter/eess-ts'

const ws = workspace([
  'apps/web/tsconfig.json',
  'apps/api/tsconfig.json',
  'packages/shared/tsconfig.json',
])

describe('Architecture', () => {
  it('shared package has no unused exports', () => {
    modules(ws)
      .that()
      .resideInFolder('**/packages/shared/src/**')
      .should()
      .satisfy(noUnusedExports())
      .check()
  })
})
```

`workspace()` returns a standard `ArchProject` — all existing entry points and conditions work unchanged. Paths are sorted alphabetically; the first tsconfig after sorting provides the underlying type-checker's compiler options. Per-package facts this library tracks separately — `verbatimModuleSyntax` and project-relative glob matching (`resideInFolder('src/domain/**')` and friends) — resolve against each file's own package, not only the primary.

## Organizing Rules

Use `describe` blocks to group rules by concern:

```typescript
import { describe, it } from 'vitest'
import { project, modules, classes, slices, call, newExpr, jsxElements } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')

describe('Layer Dependencies', () => {
  it('domain must not import from infrastructure', () => {
    /* ... */
  })
  it('repositories must not import from controllers', () => {
    /* ... */
  })
})

describe('Naming Conventions', () => {
  it('controllers must end with Controller', () => {
    /* ... */
  })
  it('services must end with Service', () => {
    /* ... */
  })
})

describe('Body Analysis', () => {
  it('repositories must not call parseInt directly', () => {
    /* ... */
  })
  it('services must use typed errors', () => {
    /* ... */
  })
})

describe('JSX Rules', () => {
  it('no raw HTML form elements', () => {
    jsxElements(p)
      .that()
      .areHtmlElements('button', 'input', 'select')
      .should()
      .notExist()
      .because('use design system components')
      .check()
  })
  it('images must have alt text', () => {
    jsxElements(p).that().areHtmlElements('img').should().haveAttribute('alt').check()
  })
})
```

### Named Selections

Save a predicate chain for reuse across multiple rules:

```typescript
const repositories = classes(p).that().extend('BaseRepository')

repositories.should().notContain(call('parseInt')).check()
repositories.should().notContain(newExpr('Error')).check()
repositories.should().beExported().check()
```

### Multiple Rule Files

Split rules across files for larger projects:

```
tests/
├── arch/
│   ├── layers.test.ts
│   ├── naming.test.ts
│   ├── body-analysis.test.ts
│   └── type-safety.test.ts
```

## CI Integration

Architecture rules are tests. If your CI already runs tests, it already runs architecture rules. No extra setup needed.

```yaml
# .github/workflows/ci.yml
- run: npm test
```

### GitHub Actions Annotations

Violations appear inline on PR diffs automatically when running in GitHub Actions:

```typescript
import { detectFormat } from '@nielspeter/eess-ts'

const format = detectFormat() // 'github' in CI, 'terminal' locally

modules(p)
  .that()
  .resideInFolder('**/domain/**')
  .should()
  .onlyImportFrom('**/domain/**', '**/shared/**')
  .check({ format })
```

## CLI

eess-ts also runs standalone without a test runner — for pre-commit hooks, CI pipelines, or one-off audits. See the [CLI documentation](/cli) for all commands, options, watch mode, and config file setup.

```bash
npx @nielspeter/eess-ts check arch.rules.ts
npx @nielspeter/eess-ts check arch.rules.ts --watch
```

## Next Steps

- [What to Check](/what-to-check) — scan the recipe gallery to see what eess-ts can enforce
- [Core Concepts](/core-concepts) — understand the fluent chain and how rules work
- [API Reference](/api-reference) — full list of every export
