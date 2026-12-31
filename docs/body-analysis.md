# Body Analysis

Body analysis is the signature feature of eess-ts. While other tools check import paths, eess-ts inspects what happens _inside_ function and method bodies -- the actual AST of call expressions, constructor invocations, property access, and arbitrary expressions.

## What Body Analysis Is

Most architecture tools operate at the module level: "file A imports file B." That catches dependency violations but misses patterns like:

- A repository calling `parseInt()` instead of its base class helper
- A service throwing `new Error()` instead of a typed domain error
- A wrapper constructing `new URLSearchParams()` instead of using the shared utility
- Production code calling `console.log`

Body analysis fills this gap. It traverses the AST inside every method body (for classes) or function body (for functions) and matches against expression patterns you define.

## Matchers

Matchers are the building blocks of body analysis rules. Each matcher targets a specific kind of AST node -- function calls, constructor invocations, property access, object properties, or arbitrary expressions. You pass a matcher to a condition like `notContain()` to define what should (or should not) appear inside method and function bodies.

Ten matchers cover the most common patterns:

### `call(target)`

Matches function and method call expressions. Use this to ban specific function calls (like `parseInt` or `console.log`) or require that certain methods are invoked (like `this.validate`). This is the most frequently used matcher.

```typescript
import { call } from '@nielspeter/eess-ts'

call('parseInt') // matches parseInt(x, 10)
call('console.log') // matches console.log('hello')
call('this.extractCount') // matches this.extractCount(result)
call(/^parse/) // matches parseInt, parseFloat, parseSomething
```

`call()` compares the text in front of the parentheses. `call('readFileSync')` does not see `fs.readFileSync()`, nor a function imported under another name: to forbid a function that is imported, see [below](#ban-a-function-that-is-imported).

### `newExpr(target)`

Matches constructor invocations (`new ...`). Use this to forbid direct instantiation of certain classes -- for example, banning `new Error()` in favor of typed domain errors, or banning `new URLSearchParams()` in favor of a shared utility.

```typescript
import { newExpr } from '@nielspeter/eess-ts'

newExpr('Error') // matches new Error('message')
newExpr('URLSearchParams') // matches new URLSearchParams(params)
newExpr('Function') // matches new Function('return 1')
newExpr(/^(?!Typed)Error$/) // matches new Error but not new TypeError
```

### `access(target)`

Matches property access expressions. Use this to detect direct access to globals like `process.env` or `document`, which should typically go through an abstraction layer for testability and portability. `access()` compares text, so `process['env']` and `globalThis.process.env` are not `process.env` to it; for the environment, `noProcessEnv()` reads those spellings too.

```typescript
import { access } from '@nielspeter/eess-ts'

access('process.env') // matches process.env.DATABASE_URL
access('this.config') // matches this.config.timeout
access(/^document\./) // matches document.querySelector, document.getElementById
```

### `property(name, value?)`

Matches property assignments in object literals by name and optional value. Use this when your architectural rules target configuration or schema definitions rather than executable code -- for example, ensuring JSON schemas always set `additionalProperties: false`, or that config objects use specific modes. Reach for `property()` instead of `expression()` when you need to match a specific key-value pair in an object literal.

```typescript
import { property } from '@nielspeter/eess-ts'

property('additionalProperties', true) // matches additionalProperties: true
property('type', 'object') // matches type: 'object' (no quotes needed)
property('maximum', 100) // matches maximum: 100
property(/^additional/) // matches any property starting with 'additional'
property('mode', /^'(strict|loose)'$/) // matches mode: 'strict' or 'loose' (RegExp uses raw getText())
```

Value matching uses semantic comparison for primitives (`boolean`, `number`, `string` via `getLiteralValue()`). `RegExp` values match against the raw source text including quotes. Omit the value parameter for name-only matching.

> **Note:** `property()` targets `PropertyAssignment` nodes. It does not match shorthand properties (`{ schema }`) or computed property names (`{ [key]: value }`).

### `expression(target)`

Matches any expression by its raw source text. This is the catch-all matcher -- use it as a fallback when `call()`, `newExpr()`, `access()`, and `property()` do not cover your case. Because it matches against `getText()` output, it is less precise than the specialized matchers but more flexible.

```typescript
import { expression } from '@nielspeter/eess-ts'

expression('eval') // matches eval('code')
expression(/JSON\.parse/) // matches JSON.parse(str)
```

### `jsxElement(tag)`

Matches JSX elements by tag name. Use this to detect raw HTML elements or specific components inside function/module bodies. This is a **tag-only** matcher — for attribute-level rules, use the [`jsxElements()` entry point](/jsx).

```typescript
import { jsxElement } from '@nielspeter/eess-ts'

jsxElement('div') // matches <div>...</div> and <div />
jsxElement('Button') // matches <Button>...</Button>
jsxElement(/^motion\./) // matches <motion.div>, <motion.span>, etc.
```

```typescript
// Functions in pages/ must not render raw <div>
functions(p).that().resideInFile('**/pages/**/*.tsx').should().notContain(jsxElement('div')).check()
```

### `jsxText()`

Matches hardcoded JSX text content — the children of JSX elements. Where `jsxElement()` matches elements by tag and the [`jsxElements()` entry point](/jsx) handles attribute values, `jsxText()` closes the remaining gap: literal prose rendered as element children. The motivating use case is i18n enforcement — "no hardcoded user-facing text; everything goes through `t()`".

It matches `JsxText` nodes with non-whitespace content, plus `JsxExpression` nodes wrapping a bare string literal or no-substitution template literal (which render identically to plain text and would otherwise be a trivial bypass). It does **not** match inter-element whitespace, dynamic expressions like `{count}` or `{t("save")}`, templates with substitution, or attribute values — braced or quoted (`title={"Save"}`, `title="Save"`), which are the domain of the [`jsxElements()` entry point](/jsx). No letter-presence filter is baked in — `<div>123</div>` matches. The matcher takes no options: to narrow which text is flagged, scope the rule with folder/file predicates or `.excluding(...)`.

```typescript
import { jsxText } from '@nielspeter/eess-ts'

// matches:   <button>Save</button>   <div>{"Save"}</div>   <div>{`Save`}</div>
// no match:  <div>{count}</div>   <div>{t("save")}</div>   <div>{`Hi ${name}`}</div>   <img alt={"x"} />
```

> **Note:** text inside translation-wrapper components like `<Trans>` or `<FormattedMessage>` is also JSX text content, so it matches too. If your i18n setup uses those, scope them out with folder/file predicates, `.excluding(...)`, or a custom matcher.

```typescript
// Components must route user-facing text through t()
modules(p)
  .that()
  .resideInFolder('src/components/**')
  .should()
  .notContain(jsxText())
  .because('User-facing text must go through t()')
  .check()
```

### `typeAssertion(options?)`

Matches type assertion expressions — both `as Type` and the legacy angle-bracket `<Type>value` form. By default, `as const` is excluded from matches (it narrows types rather than widening them, so it's idiomatic for literal preservation). Pass `{ allowConst: false }` to match `as const` too.

Does NOT match `satisfies` expressions — those are validation, not assertions, and should not be banned.

| Option                  | Matcher matches `as const`? | With `notContain()` — is `as const` allowed in code? |
| ----------------------- | --------------------------- | ---------------------------------------------------- |
| default (`{}`)          | no                          | yes — idiomatic literal preservation                 |
| `{ allowConst: false }` | yes                         | no — bans ALL `as` expressions                       |

```typescript
import { typeAssertion } from '@nielspeter/eess-ts'

typeAssertion() // matches `data as User`, `<User>data`; skips `as const`
typeAssertion({ allowConst: false }) // matches all `as` expressions including `as const`
```

```typescript
// No type assertions anywhere in src/
modules(p).that().resideInFolder('**/src/**').should().notContain(typeAssertion()).check()
```

### `nonNullAssertion()`

Matches `!` non-null assertion expressions.

```typescript
import { nonNullAssertion } from '@nielspeter/eess-ts'

nonNullAssertion() // matches `user!`, `arr[0]!`, `fn()!`
```

```typescript
// No ! assertions in domain code — handle null explicitly
functions(p).that().resideInFolder('**/domain/**').should().notContain(nonNullAssertion()).check()
```

### Composition with `within()`

Matchers are lego bricks — they compose with any body-analysis entry point, including scoped rules via `within()`:

```typescript
import { calls, within, typeAssertion, nonNullAssertion } from '@nielspeter/eess-ts'

// Ban `as` inside vitest `describe()` callbacks — test code must be type-safe too
within(calls(p).that().withMethod('describe'))
  .functions()
  .should()
  .notContain(typeAssertion())
  .check()

// Ban `!` inside route handler callbacks only, allow elsewhere
within(
  calls(p)
    .that()
    .onObject('app')
    .and()
    .withMethod(/^(get|post|put|delete)$/),
)
  .functions()
  .should()
  .notContain(nonNullAssertion())
  .check()
```

### `comment(pattern)`

Matches comments attached to AST nodes -- leading and trailing comment ranges. Use this to detect TODO markers, deferred-work stubs, or hack annotations in code bodies.

```typescript
import { comment, STUB_PATTERNS } from '@nielspeter/eess-ts'

comment('HACK') // matches // HACK: workaround for...
comment(/FIXME/) // matches // FIXME: this needs cleanup
comment(STUB_PATTERNS) // matches TODO, FIXME, HACK, XXX, STUB, "not implemented", etc.
```

The exported `STUB_PATTERNS` constant matches common deferred-work markers: `TODO`, `FIXME`, `HACK`, `XXX`, `STUB`, `DEFERRED`, `PLACEHOLDER`, `not implemented`, and `coming soon`.

```typescript
// No stub comments in production code
functions(p).that().resideInFolder('**/src/**').should().notContain(comment(STUB_PATTERNS)).check()
```

## String vs Regex

All matchers accept either a string (exact match) or a regex (pattern match):

```typescript
// Exact match -- only parseInt
call('parseInt')

// Pattern match -- parseInt, parseFloat, parseSomething
call(/^parse/)

// Exact match -- only new Error
newExpr('Error')

// Pattern match -- new Error, new TypeError, new RangeError
newExpr(/Error$/)
```

## Optional Chaining

Optional chaining is automatically normalized. `this?.foo` matches the same pattern as `this.foo`:

```typescript
// Both of these match:
//   this.extractCount(result)
//   this?.extractCount(result)
call('this.extractCount')
```

## Conditions

Conditions combine with matchers to form the `.should()` clause of a body analysis rule. They determine whether a matched expression must be present, must be absent, or should be replaced by an alternative.

### `contain(matcher)`

Asserts that every matched class or function must include at least one occurrence of the matched expression in its body. Use this to enforce that certain methods are always called -- for example, requiring that all repositories call `this.validate`.

```typescript
classes(p).that().extend('BaseRepository').should().contain(call('this.validate')).check()
```

### `notContain(matcher)`

Asserts that the matched expression must not appear anywhere in the body. This is the most common body analysis condition -- use it to ban unsafe functions, raw constructors, or direct access to globals that should go through an abstraction.

```typescript
classes(p).that().extend('BaseRepository').should().notContain(call('parseInt')).check()
```

### `useInsteadOf(banned, replacement)`

Combines a ban with a suggested alternative. It asserts the banned expression is absent and includes the replacement in the violation message as guidance. Use this instead of a bare `notContain()` when there is a clear migration path -- it produces more actionable violation messages.

```typescript
classes(p)
  .that()
  .extend('BaseRepository')
  .should()
  .useInsteadOf(call('parseInt'), call('this.extractCount'))
  .rule({
    id: 'repo/no-parseint',
    because: 'BaseRepository provides extractCount() which handles type coercion safely',
    suggestion: 'Replace parseInt(x, 10) with this.extractCount(result)',
  })
  .check()
```

## Class vs Function Scope

Body analysis works on both classes and functions, but the scope differs:

- **`classes(p)`** -- `notContain` checks all the code each matched class runs: its members' code (method, constructor and accessor bodies, parameter defaults, property initializers and static blocks), every decorator expression, computed member names and the `extends` expression. `contain` checks member code only, so a decorator or base class cannot satisfy it. A **comment** matcher also reads the comments in a member's parameter list ([bug 0325](../work/bugs/fixed/0325-the-class-search-reads-no-comment-on-a-parameter.md)) — not the member's own docstring, which is not code — and under `contain` not one inside a parameter's decorator
- **`functions(p)`** -- checks the code each matched function/arrow/method runs, individually: its body, and what its parameters run — a default, and a destructured or rest parameter's defaults and computed keys. The subjects are a file's functions, the functions inside its namespaces, a class's function members — those of a class expression held by a variable included — and, with `includeObjectLiteralFunctions`, an object literal's function values and accessors ([bug 0321](../work/bugs/fixed/0321-function-positions-no-function-rule-reads.md)). A static block, a class field that holds no function, and a callback passed inline to a call are **not** function subjects: the class and module rules read those

```typescript
// Check all the code each matched class runs
classes(p).that().extend('BaseService').should().notContain(newExpr('Error')).check()

// Check function bodies (includes standalone functions AND arrow functions)
functions(p)
  .that()
  .resideInFolder('**/wrappers/**')
  .should()
  .notContain(newExpr('URLSearchParams'))
  .check()
```

## Advanced: Standalone Body Analysis Conditions

For composition with custom rules, standalone condition functions are available:

```typescript
import {
  classContain,
  classNotContain,
  classUseInsteadOf,
  functionContain,
  functionNotContain,
  functionUseInsteadOf,
} from '@nielspeter/eess-ts'
```

These return `Condition<ClassDeclaration>` or `Condition<ArchFunction>` that can be passed to `.satisfy()` or combined with other conditions.

## Real-World Examples

### Ban `parseInt` -- Require Shared Helper

```typescript
classes(p)
  .that()
  .extend('BaseRepository')
  .should()
  .useInsteadOf(call('parseInt'), call('this.extractCount'))
  .rule({
    id: 'repo/no-parseint',
    because: 'BaseRepository provides extractCount() which handles type coercion safely',
    suggestion: 'Replace parseInt(x, 10) with this.extractCount(result)',
  })
  .check()
```

### Ban `new Error()` -- Require Typed Domain Errors

```typescript
classes(p)
  .that()
  .extend('BaseService')
  .should()
  .notContain(newExpr('Error'))
  .rule({
    id: 'error/typed-errors',
    because: 'Generic Error loses context and prevents consistent API error responses',
    suggestion: 'Use NotFoundError, ValidationError, or DomainError instead',
  })
  .check()
```

### Ban `new URLSearchParams()` -- Require Utility

```typescript
functions(p)
  .that()
  .resideInFolder('**/wrappers/**')
  .should()
  .notContain(newExpr('URLSearchParams'))
  .rule({
    id: 'sdk/no-raw-urlsearchparams',
    suggestion: 'Use buildQueryString() utility',
  })
  .check()
```

### Ban `console.log` in Production Code

```typescript
import { noConsoleLog } from '@nielspeter/eess-ts/rules/security'

classes(p)
  .that()
  .resideInFolder('**/src/**')
  .should()
  .satisfy(noConsoleLog())
  .because('use a logger abstraction')
  .check()
```

### Ban `eval()`

```typescript
import { noEval } from '@nielspeter/eess-ts/rules/security'

classes(p).should().satisfy(noEval()).because('eval is a security risk').check()
```

### Ban a Function That Is Imported

"Nobody runs a shell." The function has one name where it is exported, and a file may call it by another, or through its module. `call()` compares the text in front of the parentheses and passes over most of these forms. What stands in every file that imports the function is its **name**, so ask for the name, with a matcher of your own:

```typescript
import { modules, project, type ExpressionMatcher } from '@nielspeter/eess-ts'
import { SyntaxKind } from 'ts-morph'

const named = (name: string): ExpressionMatcher => ({
  description: `the name '${name}'`,
  syntaxKinds: [SyntaxKind.Identifier, SyntaxKind.StringLiteral],
  matches: (node) => node.getText().replace(/^['"]|['"]$/g, '') === name,
})

modules(project('tsconfig.json'))
  .that()
  .importFrom('node:child_process')
  .should()
  .notContain(named('exec'))
  .because('a command is run by src/shell.ts alone')
  .check()
```

What `notContain()` says of each form, by the matcher it is given. The last column is the rule above, which looks only at the files that import the module:

| The code                                                              | `call('exec')` | `call(/\bexec$/)` | `named('exec')` | with `importFrom` |
| --------------------------------------------------------------------- | -------------- | ----------------- | --------------- | ----------------- |
| `import { exec } from 'node:child_process'; exec('ls')`               | finds          | finds             | finds           | finds             |
| `import { exec as run } from 'node:child_process'; run('ls')`         | passes         | passes            | finds           | finds             |
| `import cp from 'node:child_process'; cp.exec('ls')`                  | passes         | finds             | finds           | finds             |
| `import * as cp from 'node:child_process'; cp.exec('ls')`             | passes         | finds             | finds           | finds             |
| `import * as cp from 'node:child_process'; cp['exec']('ls')`          | passes         | passes            | finds           | finds             |
| `const { exec: run } = await import('node:child_process'); run('ls')` | passes         | passes            | finds           | finds             |
| `import { exec } from 'node:child_process'; export const run = exec`  | passes         | passes            | finds           | finds             |
| `export { exec as run } from 'node:child_process'`                    | passes         | passes            | finds           | finds             |
| `import { run } from './shell.js'; run('ls')`                         | passes         | passes            | passes          | passes            |
| `const exec = (s: string) => s; exec('ls')`                           | finds          | finds             | finds           | passes            |
| `/x/.exec('text')`                                                    | passes         | finds             | finds           | passes            |

- **What the name misses:** a call through a module of your own that hands the function on under another name (the row of `./shell.js`). The file that hands it on is found, where the rule looks at it. A key put together at run time, `cp[key]`, is found by nothing.
- **Ask it of `modules()`, not of `functions()`.** The import stands outside every function, and a rule over `functions()` is refused where its matcher is your own: it takes `call()`, `access()` and the others of this page.
- **`importFrom` takes away the last two rows:** another function of the same name, and another's method. It also leaves out a file that takes the function through a module of your own. A name that nothing else in your project has needs no `importFrom`.
- **Where no file imports the module, the rule fails** and says that it examined nothing. Declare that with `.expectEmpty()`, which fails on the day a file does import it, or leave `importFrom` out.
- Where nobody may use the module at all, forbid the import: `.should().notImportFrom('node:child_process')`.

### Ban `process.env` in Domain Layer

```typescript
import { noProcessEnv } from '@nielspeter/eess-ts/rules/security'

classes(p)
  .that()
  .resideInFolder('**/domain/**')
  .should()
  .satisfy(noProcessEnv())
  .because('use dependency injection for configuration')
  .check()
```

### Ban `new Function()` Constructor

```typescript
import { noFunctionConstructor } from '@nielspeter/eess-ts/rules/security'

classes(p)
  .should()
  .satisfy(noFunctionConstructor())
  .because('new Function() is equivalent to eval')
  .check()
```

### Scoped Body Analysis with `within()`

Check what happens inside callback functions of specific call expressions:

```typescript
import { calls, call, within } from '@nielspeter/eess-ts'

const routes = calls(p)
  .that()
  .onObject('app')
  .and()
  .withMethod(/^(get|post|put|delete|patch)$/)

// Within route handlers, enforce error handling
within(routes).functions().should().contain(call('handleError')).check()
```

## Known Limitations

- **`call()` does not follow an import.** `call('readFileSync')` won't match `fs.readFileSync()`, and `call('exec')` won't match `run()` of `import { exec as run }`. [What to ask instead](#ban-a-function-that-is-imported).
- **Destructured calls** are not matched. `const { parse } = JSON; parse(str)` won't match `call('JSON.parse')`.
- **No cross-file tracing.** Body analysis inspects the AST of the current file. If a function delegates to another file, that delegation is not followed.
- **Dynamic expressions** like `obj[methodName]()` are not matchable by name.
- **`expression()` deduplicates ancestor matches.** Since `expression()` walks all AST descendants, parent nodes whose `getText()` contains the same pattern are automatically filtered out — only the deepest matching node is reported. This prevents inflated violation counts (e.g., one `reply.code(400)` producing 10+ violations from ancestor nodes). When several nodes cover exactly the same text — a statement without a semicolon and its expression, a shorthand property and its name, a call's only argument — one of them is reported, once.
