# Cross-validation — `eess-crossvalidate`

Bind two dialects' artifacts and **fail the build when they drift**. This is what makes eess artifacts _siblings_ rather than one being the source of truth for the others: a diagram and its code, or an ADR and its tests, are held in agreement in both directions.

The generic engine lives in the kernel: `correspondence()` binds two element `Selection`s (from any dialects) and checks completeness both ways plus relation preservation. This package ships the **dialect-coupled presets** — the pairs that must import two concrete dialects.

## Install

```bash
npm install -D @nielspeter/eess-crossvalidate
```

Every preset here reports the same way: by default it prints its findings and throws
`ArchRuleError`. Pass `{ report: 'return' }` to get the findings back as a list instead, or
`{ format: 'json' }` for a machine-readable stream.

## Mermaid ↔ TypeScript

Every class in the diagram must exist in code, and every class in code must appear in the diagram:

```typescript
import { diagramMatchesCode } from '@nielspeter/eess-crossvalidate/mermaid-ts'
import { project } from '@nielspeter/eess-ts'
import { diagram } from '@nielspeter/eess-mermaid'

diagramMatchesCode(diagram('docs/architecture.mmd'), project('tsconfig.json'))
```

If the code gains a class the diagram doesn't have (or vice versa), the build fails with a two-sided, actionable message — class-level correspondence, both directions.

## Markdown ↔ TypeScript

Every `it('…')` cited in an ADR's enforcement table must exist as a real test:

```typescript
import { adrCitationsResolve } from '@nielspeter/eess-crossvalidate/md-ts'
import { corpus } from '@nielspeter/eess-md'
import { project } from '@nielspeter/eess-ts'

adrCitationsResolve(corpus({ roots: ['docs/**'] }), project('tsconfig.json'), {
  dir: 'docs/adr/**',
})
```

This closes the loop `eess-md` opens: `eess-md` checks the table is well-formed; `eess-crossvalidate` checks its citations resolve against the compiled test AST — so an ADR can't claim a test that doesn't exist, and a renamed test can't silently orphan its ADR.

## Markdown ↔ Gherkin

Every scenario a markdown story cites — a backticked `.feature` path plus an optional quoted title — must exist in the loaded feature set:

```typescript
import { scenarioCitationsResolve } from '@nielspeter/eess-crossvalidate/md-gherkin'
import { corpus } from '@nielspeter/eess-md'
import { features } from '@nielspeter/eess-gherkin'

// a story cites `checkout.feature` · 'Apply a valid code'
scenarioCitationsResolve(
  corpus({ roots: ['docs/**'] }),
  features({ roots: ['features/**/*.feature'] }),
)
```

Three failure modes fail the build: the cited feature file is missing, the path is ambiguous, or the scenario title doesn't exist. Spec↔spec — it binds a _story_ to the _behaviour spec_ it references, so a renamed or deleted scenario can't silently orphan the story that cites it.

## Gherkin ↔ TypeScript

The mirror image of the above, one layer down: instead of a story citing a scenario, a **test** cites the scenario it proves — in its `it()` title, using the same convention. Both directions are gated:

```typescript
import { scenarioTestsResolve, scenariosCovered } from '@nielspeter/eess-crossvalidate/gherkin-ts'
import { features } from '@nielspeter/eess-gherkin'
import { project } from '@nielspeter/eess-ts'

const set = features({ roots: ['features/**/*.feature'] })
const p = project('tsconfig.json')

scenarioTestsResolve(p, set) // every it('checkout.feature › Apply a valid code') resolves
scenariosCovered(p, set) // every scenario is cited by at least one test
```

`scenarioTestsResolve` catches a test orphaned by a renamed or deleted scenario; `scenariosCovered` catches a scenario shipped with no test at all — the pincer that keeps `.feature` files and the test suite from drifting apart. The citation is read from the test AST by eess's native engine, from the project eess-ts loads, so it also sees `it.only`, `it.skip`, and the `test` alias. Because coverage keys on `relPath + title`, pair it with eess-gherkin's `haveUniqueTitles` so duplicate scenario titles can't let one citation cover its twin.

**Honest scope:** it proves a test _cites_ a scenario, not that the test _exercises_ its behaviour — that last step is Tier 2, still open. eess dogfoods this pairing on itself (at packages/crossvalidate/specs/scenario-binding.feature): `scenario-binding.feature` · 'A cited scenario resolves to a real scenario' is a use case, proven by a test whose `it()` titles cite its scenarios, gated live in `check:crossval`.

## Hold a site to its backend's API contract

A backend can write its API contract to a file: an `openapi.json` lists every operation it offers. A site that writes its paths by hand can be held to that file, so that a call to an operation that is not there fails the build and not the page. The rules read the site's code and the contract file. They never read the backend, so the backend can be in any language.

It fits when the contract file is in the site's repository, because the backend is there too or because the repository holds a copy. A site that calls through a client generated from the contract does not need it: the compiler holds its paths.

`correspondence()` holds two lists to each other. Here one is a selection, the calls on `api`, the object every call to the backend goes through. The other is a list the rule file reads from the contract:

```typescript
import { readFileSync } from 'node:fs'
import {
  calls,
  createViolation,
  defineCondition,
  modules,
  project,
  type ArchCall,
} from '@nielspeter/eess-ts'
import { correspondence } from '@nielspeter/eess-crossvalidate/md-ts'

const CONTRACT = 'openapi.json'
const CLIENT = 'api'
const METHODS = ['get', 'put', 'post', 'delete', 'options', 'head', 'patch', 'trace']

// The path a call writes, with {} for each parameter and without its query. Undefined where the
// call does not write the whole path.
function pathOf(call: ArchCall): string | undefined {
  const [argument] = call.getArguments()
  const kind = argument?.getKindName()
  const text = argument?.getText().slice(1, -1) ?? ''
  if (kind === 'StringLiteral' || kind === 'NoSubstitutionTemplateLiteral') {
    return text.split('?')[0]
  }
  if (kind !== 'TemplateExpression') return undefined
  const path = text.replace(/(?<=\/)\$\{[^{}]*\}(?=[/?]|$)/g, '{}').split('?')[0]
  return path?.includes('${') ? undefined : path
}

// A call whose path cannot be read is named as that, which no operation matches, so it is a
// finding. Never leave such a call out: nobody would hear of it.
function nameOf(call: ArchCall): string {
  const method = call.getMethodName()?.toUpperCase()
  const written = call.getArguments()[0]?.getText()
  return `${method} ${pathOf(call) ?? `(this path cannot be read: ${written})`}`
}

function operationsOf(file: string): { name: string; file: string }[] {
  const contract: { paths?: Record<string, Record<string, unknown>> } = JSON.parse(
    readFileSync(file, 'utf8'),
  )
  return Object.entries(contract.paths ?? {}).flatMap(([path, item]) =>
    Object.keys(item)
      .filter((key) => METHODS.includes(key))
      .map((method) => ({ name: `${method.toUpperCase()} ${path}`, file })),
  )
}

// The calls are found by the client's name. True where that name is called, as in api.get(…), where
// it is only given (by an import, a declaration, a parameter, a key), and in a type or a comment.
// Any other use can hide a call.
const GIVEN =
  /^(ImportClause|Parameter|VariableDeclaration|PropertyAssignment|PropertySignature|EnumMember|JsxAttribute) /
type Node = ReturnType<ArchCall['getArguments']>[number]
function keepsTheName(name: Node): boolean {
  const parent = name.getParent()
  const call = parent?.getParent()
  const kinds = `${parent?.getKindName()} in ${call?.getKindName()}`
  const leads = (node?: Node) => node?.getStart() === name.getStart()
  if (kinds === 'PropertyAccessExpression in CallExpression') return leads(call)
  if (GIVEN.test(kinds)) return leads(parent)
  if (/^(ImportSpecifier|ExportSpecifier|BindingElement) /.test(kinds)) {
    return parent?.getText() === name.getText()
  }
  return /^(JSDoc|TypeQuery)/.test(kinds)
}

const site = project('tsconfig.json')
const sides = {
  left: calls(site)
    .that()
    .onObject(CLIENT)
    .select({
      label: 'call of the site',
      identify: (call) => ({
        name: nameOf(call),
        file: call.getSourceFile().getFilePath(),
        line: call.getNode().getStartLineNumber(),
      }),
    }),
  right: {
    label: 'operation of the contract',
    elements: operationsOf(CONTRACT),
    identify: (operation: { name: string; file: string }) => operation,
  },
  keyBy: {
    left: nameOf,
    right: (operation: { name: string }) => operation.name.replace(/\{[^{}]*\}/g, '{}'),
  },
}

export default [
  correspondence(sides)
    .should()
    .beComplete({ direction: 'left-to-right' })
    .expectNonEmpty() // without it, a rule that finds no call at all passes
    .rule({
      id: 'shop/calls-are-in-the-contract',
      because:
        'a call the contract does not list fails when the site runs, and nothing says so before',
      suggestion: `Call an operation ${CONTRACT} lists. A path that cannot be read: write it whole in the call, as one text or as a template whose parameters stand between slashes.`,
    }),

  // What keeps the rule above honest: it sees no call that is not written api.get(…).
  modules(site)
    .should()
    .satisfy(
      defineCondition(`use ${CLIENT} only as ${CLIENT}.<method>(…)`, (files, context) =>
        files
          .filter((file) => file.getFullText().includes(CLIENT))
          .flatMap((file) => file.getDescendants())
          .filter((node) => node.getKindName() === 'Identifier' && node.getText() === CLIENT)
          .filter((name) => !keepsTheName(name))
          .map((name) => createViolation(name, `this use is not ${CLIENT}.<method>(…)`, context)),
      ),
    )
    .rule({
      id: 'shop/the-client-is-called-by-its-name',
      because: 'a call made on the client in another form is held to no contract, in silence',
      suggestion: `Import ${CLIENT} under its own name and call it where it is used: ${CLIENT}.get('/orders'). Something else called ${CLIENT}: give it another name. A use that hides no call: write \`// eess-exclude shop/the-client-is-called-by-its-name: <reason>\` above it.`,
    }),

  // An option, for a site that is the only caller: every operation has a call.
  correspondence(sides)
    .should()
    .beComplete({ direction: 'right-to-left' })
    .expectNonEmpty()
    .excluding('GET /health') // the load balancer calls it
    .expectAllExcluded() // the exclusions above may be all this rule finds
    .rule({
      id: 'shop/operations-have-a-call',
      because: 'an operation nobody calls is kept, tested and secured for nothing',
      suggestion:
        'Call it, take it out of the service, or name it in .excluding() with its caller.',
    }),
]
```

Install `@nielspeter/eess-ts` beside this package, and run `npx @nielspeter/eess-ts check api-contract.rules.ts` in the site's folder. A finding ends the run with exit code 1, so one step in CI is enough. In a package whose `package.json` does not say `"type": "module"`, as a Next.js application's does not, end the file's name in `.mts`.

**What the first rule finds.** Each finding has the call's file and line:

| The site writes                              | The contract has           | The finding names                                     |
| -------------------------------------------- | -------------------------- | ----------------------------------------------------- |
| `api.get('/returns')`                        | no such path               | `GET /returns`                                        |
| ``api.delete(`/orders/${id}`)``              | only `get` at that path    | `DELETE /orders/{}`                                   |
| `api.get(base + '/levels')`, `api.get(path)` | whatever the path comes to | `GET (this path cannot be read: base + '/levels')`    |
| ``api.get(`/orders/${id}`)``                 | `get /orders/{order_id}`   | nothing: `pathOf` and `keyBy` write both `/orders/{}` |

**A path that cannot be read is a finding, in every call the rule sees.** The rule reads what the call writes and runs nothing, so it cannot know what `base + '/levels'` comes to. A function that leaves such a call out keeps the rule green, and the call left out may be the one that is wrong. Keep `pathOf` small, too: it is your code, eess cannot check it, and one that turns too much into `{}` agrees with anything.

**The second rule finds the calls the first cannot see.** The first knows the client by its name, in the form `api.get(…)`, and passes over every other form without a word. So the second makes a finding of each other use of that name that can hide a call: `const { get } = api`, `const client = api`, `import { api as client }`, `api[method](path)`, `api['get'](…)`, `lib.api.get(…)`, `this.api.get(…)`, `api!.get(…)`, `list.map(api.get)`, the client handed on as an argument. It is also red for uses that hide no call, such as `config.api.url`, a hook that returns `api`, or a test that mocks the client. Give what is not the client another name. Allow one use with a comment on the line above it, `// eess-exclude shop/the-client-is-called-by-its-name: <reason>`. Leave test files out with `.that().satisfy(not(resideInFile('src/**/*.{test,spec}.{ts,tsx}')))`.

**Where the first rule is red though the call is right,** write the call so that it can be read:

| The site writes                               | Why it is red                                         | Write                                                              |
| --------------------------------------------- | ----------------------------------------------------- | ------------------------------------------------------------------ |
| `api.get('/orders/5')`                        | `5` is read as a part of the path, not as a parameter | ``api.get(`/orders/${id}`)``                                       |
| ``api.get(`/orders${qs ? `?${qs}` : ''}`)``   | the parameter does not stand between slashes          | ``api.get(`/orders?${qs}`)``, which is read                        |
| any call, where the contract has `/v1/orders` | the contract has a prefix that the client adds        | in `operationsOf`: take the prefix off                             |
| a call to a path that is a `$ref`             | the rule does not follow a reference to another file  | bundle the contract into one file first, and hold the site to that |

**When there is nothing to compare, the rule must fail too.** Some of that is eess's own, and some is yours to write:

| What happened                                      | What the run does                                           | Whose                                                                             |
| -------------------------------------------------- | ----------------------------------------------------------- | --------------------------------------------------------------------------------- |
| The contract file is missing, or empty             | fails: the rule file could not be evaluated, with the error | eess's, as long as your function lets the error through and answers no empty list |
| The contract lists no operation                    | fails: every call is a finding                              | eess's                                                                            |
| `tsconfig.json` loads no file                      | fails: the source loaded nothing                            | eess's                                                                            |
| No call is found, say after `api` got another name | fails: the rule examined nothing                            | yours: `.expectNonEmpty()`. Without it this rule passes, having compared nothing  |

**The other direction is an option.** The third rule says that every operation has a call. Leave it out if anything but this site calls the backend. An operation without a call on purpose is named in `.excluding()`, with the reason beside it; `.expectAllExcluded()` says that those may be all the rule finds, which is otherwise a finding of its own. **An exclusion that is no longer needed does not fail the run today.** When the site begins to call `GET /health`, the run prints a note (`Unused exclusion 'GET /health' …`) and passes ([bug 1124](../work/bugs/1124-a-stale-exclusion-never-fails-a-rule-even-one-that-declares-all-excluded.md)), so go through that list yourself. And a call that cannot be read leaves its operation without a call here: mend what the first rule finds first.

**What it does not catch:**

- **Whether the backend still does what its contract says.** The simplest check needs no eess rule: write the contract again in CI, and fail if it differs. For a copy, the first line fetches it again.

  ```yaml
  - run: npm run write-contract # your backend's own command, which writes openapi.json
  - run: git diff --exit-code openapi.json
  ```

- **What is sent and what comes back.** The rule compares a method and a path, no query, body or answer. Types generated from the contract hold those shapes.
- **A word where the contract has a parameter.** What stands between slashes is taken for a parameter, so ``api.get(`/orders/${tab}`)`` is read as `/orders/{}` and passes, also where `tab` is `'summary'` and the contract has no `/orders/summary`.
- **A client under another name.** A second client, `serverApi.get(…)`, is not seen until you add it to both rules. Nor is one that a function returns, `useClient().get(…)`, or one that is its file's default export and is imported under a name of the importer's choice: export it by name.
- **A call that goes past the client**, such as a `fetch` of its own. Forbid that with a rule beside these: `notContain(call(/^((window|globalThis|self)\.)?fetch$/))` over every module but the client's ([body analysis](/body-analysis)).

The rule file, the invented shop it runs on, and a test that runs it, green and red, are in eess's repository: [`examples/api-contract.rules.ts`](https://github.com/nielspeter/eess/blob/main/examples/api-contract.rules.ts) and [`examples/api-contract.test.ts`](https://github.com/nielspeter/eess/blob/main/examples/api-contract.test.ts).

## Coverage is just a direction

`beComplete()` takes a `direction`, and that one option is also the **coverage** primitive. A correspondence checks two things at once:

- `left-to-right` — every spec claim has a code counterpart (no _lying_ spec).
- `right-to-left` — every code artifact has a spec claim (no _unclaimed_ code).

The right-to-left half is coverage: run it and "every exported class is named in the diagram" or "every workspace package has a README row" becomes a build failure, not a hope. `direction: 'both'` asserts both — the spec is total over the code, and the code is total over the spec. This is the same move as the ADR `## Enforcement` table (gate on declaredness, not on hardness), pointed at code instead of clauses: it converts the _unclaimed_ surface from unknown into a failing list.

### Coverage against several specs at once

A `Selection` is a plain object (`{ elements, label, identify, sourceEmpty? }`), so a code artifact can be considered "claimed" if it appears in **any** of several specs — just concatenate their selections before the correspondence:

```typescript
const claimedAnywhere = {
  label: 'spec artifact',
  // Each element as its own side identified it.
  elements: [
    ...diagramClasses.elements.map(diagramClasses.identify),
    ...specTableRows.elements.map(specTableRows.identify),
  ],
  identify: (info) => info,
  // Carry the inputs' evidence: if either loaded nothing, the merge did too.
  ...(diagramClasses.sourceEmpty || specTableRows.sourceEmpty ? { sourceEmpty: true } : {}),
}
```

No kernel change — the merge is ordinary code. Carry `sourceEmpty` across it: a diagram that loaded
nothing, merged with a spec table that did, must still report its empty source rather than pass. Bind `claimedAnywhere` right-to-left against the code selection and a class claimed by neither the diagram nor a spec table fails the gate.

See the [package README](https://github.com/NielsPeter/eess/tree/main/packages/crossvalidate) for both presets and the underlying `correspondence()` primitive.
