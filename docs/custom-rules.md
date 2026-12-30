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
own checker. A member of ts-morph the view does not answer fails the rule with an error naming it: a
method when you call it, a property when you read it. It is never guessed, and a function that catches
the error is failed all the same.

**A node is one object per project, file and node for as long as the project's files stay unchanged**, so what you
keep of it in one call (in a `Set` or a `WeakSet`, as a `Map` key, to compare with `===`) is what the next call, another
function and another rule over the same `project()` are handed. So a predicate can collect and a condition look up:

```ts
const seen = new Set<SourceFile>()
const collect = definePredicate<SourceFile>('be collected', (file) => {
  seen.add(file)
  return true
})
```

The same holds of the `ArchFunction` a `functions()` rule hands you, of the elements of `calls()` and `jsxElements()`, and of
the files `p.getSourceFiles()` lists. Two `project()`s over the same file hand you two objects.

**One exception: a file eess builds no view of.** What your function reaches from it (a file, a class, a type) is another
object there than elsewhere, and so is that file itself in `p.getSourceFiles()`. Keep what they say instead, which is right
everywhere: `file.getFilePath()`, for a class its file's path and its name, for a type `getText()`. Such a file is rare. It is one whose
JSDoc comment holds a form TypeScript itself reads with an error or that few write: a `//` comment inside a type, the word `@import` in prose, a
quote in a type that nothing closes. A matcher written by hand, run over all your modules, is refused for such a file, and names it and the form.

The view holds no TypeScript compiler objects, so ts-morph's `type.compilerType`,
`symbol.compilerSymbol`, a comment range's `compilerObject` and what a node's `compilerNode` holds are
refused. Ask the view itself:

| Instead of                                  | write                                                     |
| ------------------------------------------- | --------------------------------------------------------- |
| `type.compilerType.flags & TypeFlags.Union` | `type.isUnion()`, or `type.getFlags() & TypeFlags.Union`  |
| `type.compilerType.types`                   | `type.getUnionTypes()`, `type.getIntersectionTypes()`     |
| `symbol.compilerSymbol.flags`               | `symbol.getFlags()`, `symbol.hasFlags(SymbolFlags.Class)` |
| `symbol.compilerSymbol.declarations`        | `symbol.getDeclarations()`                                |
| `node.compilerNode.kind`, `.pos`, `.end`    | `node.getKind()`, `node.getPos()`, `node.getEnd()`        |
| `range.compilerObject.pos`                  | `range.getPos()`                                          |
| `node.getProject().compilerOptions.get()`   | `node.getProject().getCompilerOptions()`                  |

A question that reads no member is answered, not refused: `'compilerType' in type` and
`typeof type.getConstraint === 'function'` are true, as on ts-morph's own, though the view has neither,
and `node.compilerNode` is an object, since ts-morph's `Node.isNode()` asks for one.

`instanceof` and `constructor` answer as on ts-morph's own objects, with the classes you import from
`ts-morph`: `node instanceof ClassDeclaration`, `type instanceof Type`, `node.constructor === ClassDeclaration`.
`Node.isClassDeclaration(node)` asks the same without comparing a class, and works in every layout: where a
process has loaded two ts-morphs, a question about a class [can be refused](#a-repository-with-two-ts-morph-versions).

Every number the view gives you or takes from you (a node's `getKind()`, a type's or symbol's
`getFlags()`, a compiler option) is in the numbering of the ts-morph your project installed, so
compare it with the enums you import from `ts-morph`, not from `typescript`, while the answers
themselves come from your project's own TypeScript. A value your ts-morph's TypeScript has no name
for is refused by name rather than guessed. Prefer the checks that never depend on numbering:
`type.isUnion()`, `type.isString()` and the rest of a type's, and `node.getKindName()`. ts-morph's own
guards (`Node.isClassDeclaration(node)`) compare a node's kind, so they do depend on it; ts-morph 27 and
28 number every kind alike.

#### A repository with two ts-morph versions

In a monorepo two packages can install different ts-morphs, and a tool can bring one of its own. The
simplest is one version for all. ts-morph 27 and 28 give most type flags (`TypeFlags`) other numbers, so
a rule that imports one and checks a project of the other would compare the two and be wrong. Such a
value is refused by name: the enum, both ts-morphs with their version and folder, and what to do. A
value they number alike, a check by name and a rule that reads no number are not refused.

Which ts-morph a rule compares with, eess-ts knows so:

- **A rule file that `eess-ts check` runs:** the ts-morph that file resolves, and each one the run has
  loaded that none of its rule files resolves, since an import brought it. Keep a package's rule file in
  that package, and its ts-morph is the project's own; two packages' rule files can be checked in one
  run. Once a condition, a preset or a tool has brought a ts-morph of its own, a value it numbers
  otherwise is refused, even if the rule was right: compare by name, or check those rules in a run that
  does not import it. That holds for every rule file judged after it in the same run. Under `--watch`,
  restart after you remove such an import, since the module stays loaded.
- **A rule you run with `.check()`**, in a script or a test: every ts-morph the process has loaded,
  since a rule can only compare with one that is loaded. A package's test is answered from any working
  directory. A process that loads two whose numbers differ is refused on both sides, for a value they
  number otherwise: run each package's rules in a process of its own. Vitest's `forks` and `threads`
  pools do, a test file at a time, unless `isolate` is off or a setup file imports the other ts-morph.
  Its `vmThreads` and `vmForks` pools share loaded modules between the files one worker runs.

**Classes are stricter than numbers.** Two copies of ts-morph have two `ClassDeclaration`s, also where both are
the same version, and a node is an instance of only one of them. So where eess-ts sees two copies a rule may
hold, by the same two rules as above, it refuses `instanceof` and `constructor` on a node, a type, a symbol, a
comment range and a project, and names both copies. A rule file that imports no ts-morph is refused as well once two
other rule files of the run have each loaded their own. So is one where `@ts-morph/common`, the package ts-morph is built on, is
loaded without the ts-morph that brought it: a bundler inlined that ts-morph (Vitest's `deps.inline`), it was taken
out of `require.cache`, or something imports `@ts-morph/common` by itself. eess-ts cannot tell these apart.

Nothing tells eess-ts who asks, so a library that asks is refused too: the deep equality of Vitest, Jest and chai, and
the message of a failed `expect(node)`, lodash's `cloneDeep()` and `isPlainObject()`, and `node instanceof Map`. These
are not: `console.log()` of a node, a type or a symbol, `JSON.stringify()`, a `Map` or `Set` of nodes, lodash's
`uniq()`, `groupBy()` and `isEqual()` of a node with itself.

Install one copy of ts-morph for both and nothing is refused (`npm ls ts-morph` shows them). Where you cannot, ask with
`Node.isClassDeclaration(node)` and compare what nodes say (`node.getText()`), or give each ts-morph's rules a process of their own.

What is not seen, and can still pass wrongly, for a number and a class alike:

- an imported condition, matcher or preset whose ts-morph another rule file of the same run, or the config file,
  also uses: it is taken to be that file's. Check the rule file that imports it in a run of its own, and
  it is refused; if the config file imports that ts-morph, take the import out of it first;
- the nodes of `project()._project`, and of a project you built yourself (`new Project(…)`): they are
  that ts-morph's own nodes and answer its own numbers, so compare them with its constants and its classes. A named type
  check of eess-ts over such a project is read with the ts-morph that made it;
- the nodes of a file eess-ts's engine has no view of, a rare form of source. eess-ts hands you the project's ts-morph's own nodes
  there. If your rule imports another copy, `instanceof` is false for them, also where both are one version;
- a constant no loaded ts-morph shows: one written as a number, or by a bundler, into your rule's file, and so a
  class of a ts-morph bundled into it whole;
- a ts-morph that a condition loads itself, with `require()`, after it has read its first number or asked its first
  `instanceof`: it is seen from the next time your function is called;
- a ts-morph taken out of `require.cache` and then loaded again: only the new copy is seen.

And for one of them only:

- a mask such as `ObjectFlags.ObjectTypeKindMask`, which the two define over different bits;
- `error instanceof InvalidOperationError`, with two copies loaded: it is false, since refusing it would fail a rule that only
  catches the error;
- a class, with a ts-morph newer than the newest eess-ts knows (28.0.0): if it gives a kind of node a class of its own, the view still
  answers with the old one, until an eess-ts release knows it.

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
        const hasJsDoc = method
          .getLeadingCommentRanges()
          .some((comment) => comment.getText().startsWith('/**'))
        if (isPublic && !hasJsDoc) {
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
          const modifiers = prop.getModifiers().map((modifier) => modifier.getText())
          if (modifiers.includes('static') && modifiers.includes('readonly')) continue // allow constants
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
