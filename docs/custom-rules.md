# Custom Rules

eess-ts provides `definePredicate()` and `defineCondition()` for encoding team-specific conventions that aren't covered by built-in rules.

## Why Custom Rules

Built-in predicates and conditions cover common patterns -- naming, imports, body analysis, metrics. But every team has domain-specific conventions that no library can anticipate out of the box:

- "Services must have a logger field"
- "Controllers must not return entity types directly"
- "All exported functions must have JSDoc"
- "No magic numbers in service methods"

Rather than requesting upstream features for each of these, `definePredicate()` and `defineCondition()` let you encode them yourself using the same fluent interface and violation reporting as built-in rules.

## `definePredicate()`

Create a custom predicate to filter elements with arbitrary logic:

```typescript
import { definePredicate, classes } from '@nielspeter/eess-ts'
import type { ClassDeclaration } from 'ts-morph'

const hasTooManyMethods = definePredicate<ClassDeclaration>(
  'has more than 10 methods',
  (cls) => cls.getMethods().length > 10,
)

// Use with .that().satisfy()
classes(p)
  .that()
  .satisfy(hasTooManyMethods)
  .should()
  .notExist()
  .because('split large classes into focused services')
  .check()
```

The node types are ts-morph's, and ts-morph is a peer dependency of eess-ts, which npm installs for
you. If your rule files import from `ts-morph` (its types, `SyntaxKind`, `Node`), declare it in your
own devDependencies (`npm install --save-dev ts-morph`, 27 or 28), as pnpm's isolated layout and Yarn
PnP require.

Your function receives eess's view of each node, typed as ts-morph's (`ClassDeclaration` here). The
native engine reads the project, and the view answers ts-morph's methods from that reading; a type
read (`getType()`, `getSymbol()`, `getBaseClass()`, `getReturnType()`) is answered by TypeScript's
own checker. A method the view does not answer fails the rule with an error naming it, even when
your function catches the error: it is never guessed.

Every number the view gives you or takes from you (a node's `getKind()`, a type's or symbol's
`getFlags()`, a compiler option) is in the numbering of the ts-morph your project installed, so
compare it with the enums you import from `ts-morph`, not from `typescript`, while the answers
themselves come from your project's own TypeScript. A value your ts-morph's TypeScript has no name
for is refused by name rather than guessed. Prefer the named checks, `type.isUnion()`,
`type.isString()`, `Node.isClassDeclaration()` and the rest: they never depend on numbering at all.
In a monorepo whose packages install different ts-morph versions, the simplest is one version for all.
Otherwise keep a package's rule file in that package, so it imports the ts-morph its project installed.
A rule file at the root that checks such a package compares the package's numbers with the root's
constants, and the two versions do not number everything alike: ts-morph 27 and 28 give most type flags
(`TypeFlags`) other numbers. A value they number otherwise is refused by name, saying which two
ts-morphs, which enum and what to do; a value they number alike (every node kind, in 27 and 28), a named
check and a rule that reads no number work as before.

`eess-ts check` knows the rule file, and compares the ts-morph it imports. A rule you run yourself, with
`.check()` in a script or a test, does not tell eess-ts where it was written, so the working directory's
ts-morph is compared: run a package's own checks from that package's folder. Two things are not seen: a
constant a rule file takes from another module, whose ts-morph is a third one, and the nodes of
`project()._project`, which are that ts-morph's own and answer its own numbers.

A project you build yourself (`new Project(…)` from `ts-morph`) is read with the ts-morph of the rule
file, or of the working directory for a rule you run yourself. If another ts-morph made it, and numbers
it otherwise, every type read of it is refused, saying where to run the rule.

### Parameterized Predicates

Create factory functions for reusable predicates:

```typescript
const hasManyMethods = (max: number) =>
  definePredicate<ClassDeclaration>(
    `has more than ${max} methods`,
    (cls) => cls.getMethods().length > max,
  )

classes(p).that().satisfy(hasManyMethods(15)).should().notExist().check()
classes(p).that().satisfy(hasManyMethods(20)).should().notExist().warn()
```

### Predicates on ArchFunction

Custom predicates work on any element type, including `ArchFunction`:

```typescript
import type { ArchFunction } from '@nielspeter/eess-ts'

const isToplevelExport = definePredicate<ArchFunction>('is a top-level export', (fn) =>
  fn.isExported(),
)

functions(p)
  .that()
  .satisfy(isToplevelExport)
  .and()
  .resideInFolder('**/handlers/**')
  .should()
  .beAsync()
  .check()
```

### Declaring the globs a predicate matches on

A predicate that filters by path should say which globs it uses. Without that it is
**opaque**: when a rule matches nothing, the vacuity diagnosis cannot tell "the glob is
dead" from "nothing was there to match", and any `or()` containing an opaque predicate
becomes undiagnosable too — one unlabelled branch makes the whole tree unreadable.

`globNode` wraps one declared glob; `globAnyOf` declares several alternatives at once.

```typescript
import { definePredicate, globNode, classes, project } from '@nielspeter/eess-ts'
import type { ClassDeclaration } from 'ts-morph'

const p = project('tsconfig.json')

const inGeneratedCode = definePredicate<ClassDeclaration>(
  'lives in generated code',
  (cls) => cls.getSourceFile().getFilePath().includes('/__generated__/'),
  // Third argument, not an options object. Without it the predicate is opaque,
  // and a rule that matches nothing cannot say whether the glob is dead or the
  // folder is empty.
  globNode({ glob: '**/__generated__/**', kind: 'file-path' }),
)

classes(p).that().satisfy(inGeneratedCode).should().notExist().check()
```

`kind` says what the glob is matched against — `'file-path'`, `'parent-dir'`,
`'import-target'`, `'specifier'` or `'literal'`. Use `globAnyOf(['a/**', 'b/**'],
'file-path')` when the predicate accepts any of several paths.

If a predicate genuinely cannot describe its matching as globs, declare that instead of
leaving it silent — an explicit "cannot be described" marker keeps the surrounding tree
diagnosable, where an undeclared predicate reads exactly like a dead one.

## `defineCondition()`

Create a custom condition to assert with arbitrary logic. Conditions receive all matched elements and return an array of violations:

```typescript
import { defineCondition, createViolation, classes } from '@nielspeter/eess-ts'
import type { ClassDeclaration } from 'ts-morph'
import type { ArchViolation, ConditionContext } from '@nielspeter/eess-ts'

const haveJsDocOnPublicMethods = defineCondition<ClassDeclaration>(
  'have JSDoc on all public methods',
  (elements: ClassDeclaration[], context: ConditionContext): ArchViolation[] => {
    const violations: ArchViolation[] = []
    for (const cls of elements) {
      for (const method of cls.getMethods()) {
        const isPublic = method.getScope() === undefined || method.getScope() === 'public'
        if (isPublic && method.getJsDocs().length === 0) {
          violations.push(
            createViolation(
              method,
              `${cls.getName() ?? 'anonymous'}.${method.getName()} is public but has no JSDoc`,
              context,
            ),
          )
        }
      }
    }
    return violations
  },
)

classes(p)
  .that()
  .areExported()
  .should()
  .satisfy(haveJsDocOnPublicMethods)
  .because('public API must be documented')
  .check()
```

### `createViolation()`

The `createViolation()` helper creates an `ArchViolation` with all the context needed for rich error output (file path, line number, code frame):

```typescript
createViolation(
  node, // the node your function was handed -- used for file, line, code frame
  message, // Human-readable description of the violation
  context, // ConditionContext passed to the condition's evaluate function
)
```

## `.satisfy()`

Plug custom predicates and conditions into the fluent chain:

```typescript
// Custom predicate in .that()
classes(p).that().satisfy(hasTooManyMethods).should().notExist().check()

// Custom condition in .should()
classes(p).that().areExported().should().satisfy(haveJsDocOnPublicMethods).check()
```

## Composing with Built-in Combinators

Use `and()`, `or()`, and `not()` to compose custom predicates with built-in ones:

```typescript
import { and, or, not, extend, implement, haveDecorator } from '@nielspeter/eess-ts'

const isService = or(extend('BaseService'), implement('IService'))
const isNotDeprecated = not(haveDecorator('Deprecated'))

classes(p).that().satisfy(and(isService, isNotDeprecated)).should().beExported().check()
```

## Real-World Examples

### Services Must Have a Logger Field

```typescript
const haveLoggerField = defineCondition<ClassDeclaration>(
  'have a logger field',
  (elements, context) => {
    const violations: ArchViolation[] = []
    for (const cls of elements) {
      const hasLogger = cls.getProperties().some((p) => p.getName() === 'logger')
      if (!hasLogger) {
        violations.push(createViolation(cls, `${cls.getName()} has no logger field`, context))
      }
    }
    return violations
  },
)

classes(p)
  .that()
  .haveNameEndingWith('Service')
  .should()
  .satisfy(haveLoggerField)
  .because('all services must use structured logging')
  .check()
```

### No Public Fields (Use Getters/Setters)

```typescript
const noPublicFields = defineCondition<ClassDeclaration>(
  'have no public fields',
  (elements, context) => {
    const violations: ArchViolation[] = []
    for (const cls of elements) {
      for (const prop of cls.getProperties()) {
        const scope = prop.getScope()
        if (scope === undefined || scope === 'public') {
          if (prop.isStatic() && prop.isReadonly()) continue // allow constants
          violations.push(
            createViolation(
              prop,
              `${cls.getName()}.${prop.getName()} is a public field -- use private + getter/setter`,
              context,
            ),
          )
        }
      }
    }
    return violations
  },
)

classes(p)
  .that()
  .resideInFolder('**/domain/**')
  .should()
  .satisfy(noPublicFields)
  .because('encapsulate state behind methods')
  .check()
```

### No Magic Numbers in Service Methods

```typescript
import { SyntaxKind } from 'ts-morph'

const noMagicNumbers = defineCondition<ClassDeclaration>(
  'have no magic numbers in method bodies',
  (elements, context) => {
    const violations: ArchViolation[] = []
    const allowed = new Set([0, 1, -1, 2, 10, 100])

    for (const cls of elements) {
      for (const method of cls.getMethods()) {
        const body = method.getBody()
        if (!body) continue
        for (const lit of body.getDescendantsOfKind(SyntaxKind.NumericLiteral)) {
          const value = Number(lit.getText())
          if (!allowed.has(value)) {
            violations.push(
              createViolation(
                lit,
                `${cls.getName()}.${method.getName()} contains magic number ${value}`,
                context,
              ),
            )
          }
        }
      }
    }
    return violations
  },
)

classes(p)
  .that()
  .haveNameEndingWith('Service')
  .should()
  .satisfy(noMagicNumbers)
  .because('extract constants for readability')
  .warn()
```
