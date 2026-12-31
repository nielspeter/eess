# Migrating to 1.0

> Written for the release tagged `v1.0.0`, the first release on eess's native engine. All six
> packages move to 1.0.0 together. Check what you have with
> `npm ls @nielspeter/eess @nielspeter/eess-ts @nielspeter/eess-md @nielspeter/eess-mermaid @nielspeter/eess-gherkin @nielspeter/eess-crossvalidate`.

| package                          | from   | to    |
| -------------------------------- | ------ | ----- |
| `@nielspeter/eess`               | 0.12.0 | 1.0.0 |
| `@nielspeter/eess-ts`            | 0.16.0 | 1.0.0 |
| `@nielspeter/eess-md`            | 0.19.0 | 1.0.0 |
| `@nielspeter/eess-mermaid`       | 0.10.0 | 1.0.0 |
| `@nielspeter/eess-gherkin`       | 0.9.0  | 1.0.0 |
| `@nielspeter/eess-crossvalidate` | 0.14.0 | 1.0.0 |

**This release swaps the engine, then fixes what the old engine answered wrongly.** Every rule of
every dialect is now judged by eess's native engine, a compiled library that `@nielspeter/eess`
loads. The engine alone gives the findings 0.22 gives; on top of it, this release fixes answers the
old engine gave wrongly and drops two defaults that decided something only you can decide. It also
removes API: eleven deprecated aliases and a set of legacy names, and it hands eess-mermaid's parse
results back as plain objects and eess-md's document trees read-only.

Seventeen of its changesets are marked breaking. Each break fails at load or compile time naming what
it lacks, throws naming what it refused, or fails a rule with a finding that says which change it
is. Every one has its section under [Breaking changes](#breaking-changes); the
[table of every changeset](#every-changeset-in-this-release) follows them.

1.0 is also a promise: from this release on, a breaking change to any eess package is a new major
version, so a `^1.0.0` range never takes one without asking.

## What the native engine means for you

- **The same findings, apart from the fixes this page lists.** Verdicts, findings, reports,
  baselines and exit codes are the ones 0.22 gives, except where a section below says a finding
  changes on purpose. A Mermaid parse failure's message is the one message the engine swap itself
  changes ([below](#mermaidunitparseerror-is-mermaidparseerror-and-its-message-says-eess-mermaid)).
- **Faster.** Projects, corpora, diagrams and feature sets are read and judged by compiled code in
  place of eess's TypeScript engine; eess-ts still asks TypeScript's checker for the type reads.
- **It needs the binding package.** `@nielspeter/eess` depends on `@nielspeter/eess-binding`, which
  installs one prebuilt library for your platform through its optional dependencies: Linux on x64
  or arm64 with glibc, and macOS on arm64. Your package manager installs it with the rest; an
  install that leaves optional dependencies out (`npm ci --omit=optional`, `--no-optional`) leaves
  it out too ([The native library](./getting-started.md#the-native-library)).
- **There is no fallback.** No JavaScript engine judges in its place. Where the library is missing
  or does not load, every rule fails, naming why
  ([No library for your platform](#no-library-for-your-platform)); none passes without being
  judged. A rule kind, option or view method the engine does not judge is refused by name, with
  what to write instead.
- **Your own functions may be called another way.** How often, and in what order, a predicate, a
  matcher, a `satisfy()` or a `mapping()` function is called is not promised: the engine may ask one
  function over every element before the next, or call it once per distinct value. A pure function
  sees no difference; one that logs or counts its calls does. When several of them throw, the error
  reported may be another one.
- **Fewer dependencies.** eess-ts, eess-md, eess-mermaid, eess-gherkin and eess-crossvalidate drop
  the packages the old engine used ([below](#fewer-dependencies)).

## Upgrading from 0.22

1. **Upgrade the packages you use together.** Every dialect at this release depends on the kernel
   at `^1.0.0`, which does not admit 0.12.x. A dialect left at its old version installs a second
   kernel beside it. `eess-crossvalidate` 1.0.0 raises its peer floors to this release's dialects
   (`>=1.0.0`), so a 0.x dialect beside it is a peer conflict: npm refuses the install
   (`ERESOLVE`), pnpm warns of an unmet peer.
2. **Install where the library is.** Run your checks, locally and in CI, on a platform the release
   ships a library for, with optional dependencies installed.
3. **Fix what no longer loads or compiles.** Each removed name fails by name: TypeScript says
   `has no exported member` or `does not exist on type`, and Node says
   `does not provide an export named` or `is not a function`. Each section under
   [Code edits](#code-edits) says what to write instead.
4. **Run your checks once and read what fails.** A run that passed on 0.22 and fails now fails for
   one of the reasons under [Builds that go red without a code edit](#builds-that-go-red-without-a-code-edit),
   and its text says which: a corpus refused at load, a rule that names `.expectAllExcluded()`, a
   finding on a line a waiver used to cover, a stale pointer in a folder that was frozen, a smell
   whose message no longer matches its baseline entry, a section rule that now finds a heading
   written with markup, or slices whose globs share a file.
5. **Fix each one as its section says.** None of them asks you to loosen a rule. Each asks you to say
   something the old default said for you, to correct a glob, or to move a waiver to the line it is
   about.
6. **Then read [Findings that can change](#findings-that-can-change).** Those are not breaking, but
   a rule can report a finding it did not report before, or stop reporting one.

## Breaking changes

Each section names the changeset it comes from, so the
[table of every changeset](#every-changeset-in-this-release) leads back to it.

### Code edits

#### No library for your platform

**Changesets:** `native-engine-kernel`, `native-engine-ts`, `native-engine-md`,
`native-engine-mermaid`, `native-engine-gherkin`, `native-engine-crossvalidate`.

**What changed.** Every rule is judged by the native library, and the release ships it for Linux on
x64 and arm64 with glibc, and for macOS on arm64. A run on another platform (Windows, macOS on
Intel, Linux with musl such as Alpine), or an install that left optional dependencies out, has no
library to judge with. Before, eess ran in Node wherever Node ran.

**What you see.** Every rule fails with an `ArchConfigError` naming the platform and why the library
did not load, then what to do; nothing is judged another way. On a platform the release ships no
library for:

```text
ArchConfigError: eess-native found no native library it can use (no-binary-for-this-platform): win32-x64-msvc: the release ships no library for this platform, only for linux-x64-gnu, linux-arm64-gnu, darwin-arm64
eess judges rules only with its native library, and no library it can use loaded here.
@nielspeter/eess-binding installs it, as an optional dependency, for Linux on x64 and arm64 (glibc) and macOS on arm64.
Install on one of those platforms with optional dependencies (not --omit=optional or --no-optional).
See "The native library" in Getting Started: https://nielspeter.github.io/eess/getting-started#the-native-library
```

On a platform it ships, where optional dependencies were left out, the first line ends
`linux-x64-gnu: the library's package @nielspeter/eess-binding-linux-x64-gnu is not installed or did
not load (Cannot find module '@nielspeter/eess-binding-linux-x64-gnu')`.

On the command line (`eess-ts check`, `doctor`, `explain` and `baseline`, `eess-mermaid check`, and
`check --watch` of both) the same five lines follow `Error: ` on stderr, with no stack, and the run exits 1, as
for any configuration error; `check --watch` prints its first line (`eess-ts — watching for changes`) and then
ends, since no edit to a watched file brings the library:

```text
Error: eess-native found no native library it can use (no-binary-for-this-platform): linux-x64-gnu: the library's package @nielspeter/eess-binding-linux-x64-gnu is not installed or did not load (Cannot find module '@nielspeter/eess-binding-linux-x64-gnu')
eess judges rules only with its native library, and no library it can use loaded here.
…
```

The refusal names the library, not a rule: no rule was judged.

**What to do.** Run eess on Linux (x64 or arm64, glibc) or macOS on arm64, with optional
dependencies installed; in CI, a glibc image (`node:24`, `node:24-slim`) in place of an Alpine one.
[The native library](./getting-started.md#the-native-library) in Getting Started lists the
platforms' packages and how to check an install. Before:

```yaml
jobs:
  architecture:
    runs-on: ubuntu-latest
    container: node:24-alpine
    steps:
      - uses: actions/checkout@v4
      - run: npm ci --omit=optional
      - run: npx @nielspeter/eess-ts check arch.rules.ts
```

After:

```yaml
jobs:
  architecture:
    runs-on: ubuntu-latest
    container: node:24-slim
    steps:
      - uses: actions/checkout@v4
      - run: npm ci
      - run: npx @nielspeter/eess-ts check arch.rules.ts
```

#### Fewer dependencies

**Changesets:** `native-engine-ts`, `native-engine-md`, `native-engine-mermaid`,
`native-engine-gherkin`, `native-engine-crossvalidate`.

**What changed.** eess-ts no longer depends on `picomatch` (it keeps ts-morph, to hand you your own
nodes and for TypeScript's checker); eess-md no longer depends on the remark and micromark packages,
`github-slugger`, `yaml` or `picomatch`; eess-mermaid no longer depends on `langium`; eess-gherkin
and eess-crossvalidate no longer depend on `picomatch`.

**What you see.** Your own code that imports one of them without declaring it, and found it only
because eess installed it, stops loading. Node prints, with your file's path:

```text
Error [ERR_MODULE_NOT_FOUND]: Cannot find package 'picomatch' imported from /your/project/arch.rules.ts
```

**What to write instead.** Declare what your code imports in your own `package.json`. Before:

```json
{
  "devDependencies": {
    "@nielspeter/eess-ts": "^0.16.0"
  }
}
```

After:

```json
{
  "devDependencies": {
    "@nielspeter/eess-ts": "^1.0.0",
    "picomatch": "^4.0.3"
  }
}
```

#### Your own functions are called as the engine needs them

**Changesets:** `native-engine-ts`, `native-engine-md`, `native-engine-mermaid`,
`native-engine-gherkin`, `native-engine-crossvalidate`.

**What changed.** A predicate, matcher, `satisfy()` or `mapping()` function is called as the engine
needs it (see [What the native engine means for you](#what-the-native-engine-means-for-you)): its
verdict is the same, and how often and in what order eess calls it is not promised.

**What you see.** Nothing from eess: the rule's verdict and findings are the same. A test of your own
that asserts how many times, or in what order, eess called your function fails on that assertion.

**What to write instead.** Assert what the rule reports, not how eess reached it. Before:

```ts
import { classes, definePredicate, project } from '@nielspeter/eess-ts'
import type { ClassDeclaration } from 'ts-morph'

const seen: string[] = []
const isService = definePredicate<ClassDeclaration>('is a service', (cls) => {
  seen.push(cls.getName() ?? '')
  return cls.getName()?.endsWith('Service') ?? false
})
classes(project('tsconfig.json'))
  .that()
  .satisfy(isService)
  .should()
  .resideInFolder('src/services/**')
  .check()
// the test then asserted `seen`: how often, and in what order, eess asked
```

After:

```ts
import { classes, definePredicate, project } from '@nielspeter/eess-ts'
import type { ClassDeclaration } from 'ts-morph'

const isService = definePredicate<ClassDeclaration>(
  'is a service',
  (cls) => cls.getName()?.endsWith('Service') ?? false,
)
const found = classes(project('tsconfig.json'))
  .that()
  .satisfy(isService)
  .should()
  .resideInFolder('src/services/**')
  .violations()
// the test asserts `found`: what the rule reports
```

#### The eleven deprecated aliases are removed (eess-ts)

**Changeset:** `native-removes-deprecated-aliases`.

**What changed.** Each alias was another name for a form that stays; the alias is gone and the form
asserts exactly what it did, so verdicts and findings do not change.

| removed                                                        | write instead                               |
| -------------------------------------------------------------- | ------------------------------------------- |
| `classes(p)….should().shouldResideInFile(glob)`                | `….should().resideInFile(glob)`             |
| `classes(p)….should().shouldResideInFolder(glob)`              | `….should().resideInFolder(glob)`           |
| `classes(p)….should().conditionHaveNameMatching(re)`           | `….should().haveNameMatching(re)`           |
| `classes(p)….should().shouldExtend(name)`                      | `….should().extend(name)`                   |
| `classes(p)….should().shouldImplement(name)`                   | `….should().implement(name)`                |
| `classes(p)….should().shouldHaveMethodNamed(name)`             | `….should().haveMethodNamed(name)`          |
| `types(p)….should().conditionHaveNameMatching(re)`             | `….should().haveNameMatching(re)`           |
| `functions(p)….should().conditionHaveNameMatching(re)`         | `….should().haveNameMatching(re)`           |
| `modules(p)….should().notImportFromCondition(...globs)`        | `….should().notImportFrom(...globs)`        |
| `modules(p)….should().notImportFromConditionWithOptions(g, o)` | `….should().notImportFromWithOptions(g, o)` |
| `fromArrowVariableDeclaration(node)`                           | `fromFunctionInitializerDeclaration(node)`  |

Only the builder methods go. The standalone conditions of the same names stay: `shouldExtend()`,
`shouldImplement()`, `shouldHaveMethodNamed()` and `conditionHaveNameMatching()` handed to
`.should(…)` or `satisfy(…)`. `fromFunctionInitializerDeclaration` reads the shapes the old name
did and more ([bug 0224](../work/bugs/fixed/0224-recommended-floor-misses-two-function-shapes.md)).

**What you see.** A rule file that calls one fails to load. TypeScript says
`Property 'shouldExtend' does not exist on type 'ClassRuleBuilder'.`, and a rule file run without a
type-check throws:

```text
TypeError: classes(...).that(...).haveNameMatching(...).should(...).shouldExtend is not a function
```

**What to write instead.** Rename the call. Before:

```ts
import { classes, modules, project } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')
classes(p)
  .that()
  .haveNameMatching(/Repository$/)
  .should()
  .shouldExtend('BaseRepository')
  .check()
modules(p)
  .that()
  .resideInFolder('src/domain/**')
  .should()
  .notImportFromCondition('src/infra/**')
  .check()
```

After:

```ts
import { classes, modules, project } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')
classes(p)
  .that()
  .haveNameMatching(/Repository$/)
  .should()
  .extend('BaseRepository')
  .check()
modules(p).that().resideInFolder('src/domain/**').should().notImportFrom('src/infra/**').check()
```

`crossLayer()` is no longer marked deprecated: use `crossProject()` for pairings that are key
equality, and `crossLayer()` for the rest (a mapping that is not key equality,
`satisfyPairCondition`, or three or more layers in one rule).

#### The kernel's preset seam is no longer on `@nielspeter/eess-ts/presets`

**Changeset:** `native-removes-legacy-api`.

**What changed.** `/presets` no longer re-exports the kernel's names it carried for compatibility:
`dispatchRule`, `finishPreset`, `validateOverrides` and the types `PresetReportOptions`,
`ReportMode`, `CollectResult`, `RuleSeverity`, `PresetBaseOptions` and `PresetDelivery`. They are on
`@nielspeter/eess-ts`'s root, as they were; the presets themselves stay on `/presets`.

**What you see.** TypeScript says
`Module '"@nielspeter/eess-ts/presets"' has no exported member 'dispatchRule'.`, and Node:

```text
SyntaxError: The requested module '@nielspeter/eess-ts/presets' does not provide an export named 'dispatchRule'
```

**What to write instead.** Import them from the root. Before:

<!-- eess-docs-code-skip: the removed import, which no longer compiles -->

```ts
import { dispatchRule, finishPreset, type PresetReportOptions } from '@nielspeter/eess-ts/presets'
```

After:

```ts
import { dispatchRule, finishPreset, type PresetReportOptions } from '@nielspeter/eess-ts'
```

#### `MermaidUnitParseError` is `MermaidParseError`, and its message says eess-mermaid

**Changeset:** `native-removes-legacy-api`.

**What changed.** The error a diagram that does not parse throws is `MermaidParseError`, exported
from `@nielspeter/eess-mermaid`'s root only. Its message starts `eess-mermaid parse failed:` where it
started `MermaidUnit parse failed:`, and so do the findings that quote it, in eess-mermaid and
eess-crossvalidate. This is the one message the engine swap changes.

**What you see.** TypeScript says
`'"@nielspeter/eess-mermaid"' has no exported member named 'MermaidUnitParseError'. Did you mean 'MermaidParseError'?`.
A diagram that does not parse throws:

```text
MermaidParseError: eess-mermaid parse failed:
parser: Expecting token of type '}' but found `-->`.
```

A test or a baseline that matches the old `MermaidUnit parse failed:` text no longer matches.

**What to write instead.** Rename the error, and match the new text. Before:

<!-- eess-docs-code-skip: the removed name, which no longer compiles -->

```ts
import { MermaidUnitParseError, parseClassDiagram } from '@nielspeter/eess-mermaid'

try {
  parseClassDiagram(text)
} catch (error) {
  if (error instanceof MermaidUnitParseError) report(error.message)
}
```

After:

```ts
import { MermaidParseError, parseClassDiagram } from '@nielspeter/eess-mermaid'

try {
  parseClassDiagram(text)
} catch (error) {
  if (error instanceof MermaidParseError) report(error.message)
}
```

#### `fromDiagram()` is removed (eess-mermaid)

**Changeset:** `native-removes-legacy-api`.

**What changed.** `fromDiagram()` and its types `BridgeOptions`, `BridgeOutput`, `BridgeRule`,
`BridgeRuleAllowedEdge`, `BridgeRuleForbiddenEdge` and `BridgeRuleInheritance` are removed. A
diagram is bound to code by eess-crossvalidate's `diagramMatchesCode`, which reports a class the
diagram has and the code lacks, and the other way round.

**What you see.** TypeScript says `has no exported member 'fromDiagram'`; Node says
`does not provide an export named 'fromDiagram'`.

**What to write instead.** Before:

<!-- eess-docs-code-skip: the removed bridge, which no longer compiles -->

```ts
import { diagram, fromDiagram } from '@nielspeter/eess-mermaid'

const bridge = fromDiagram(diagram('docs/architecture.mmd'), {
  stereotypeToFolder: { service: 'src/services' },
})
```

After:

```ts
import { diagramMatchesCode } from '@nielspeter/eess-crossvalidate/mermaid-ts'
import { diagram } from '@nielspeter/eess-mermaid'
import { project } from '@nielspeter/eess-ts'

diagramMatchesCode(diagram('docs/architecture.mmd'), project('tsconfig.json'))
```

#### eess-mermaid's parser hands back plain objects

**Changeset:** `native-engine-mermaid`.

**What changed.** `parseClassDiagram`, `parseErDiagram`, `collectClasses`, `collectRelationships`,
`collectEntities`, `collectErRelationships`, `parseDirectives`, `validateReferences` and a diagram's
`ast` give every member you read of the old langium nodes (`$type`, names, members, relationships, a
reference's `$refText`), in the same order. Langium's own members are gone: `$container`,
`$containerProperty`, `$containerIndex`, `$cstNode` (and with it a node's position), `$document`,
and a reference's `ref`. `langium` is no longer a dependency.

**What you see.** TypeScript says `Property 'ref' does not exist on type 'Reference'.`; code that
reads one without a type-check gets `undefined`.

**What to write instead.** Look a reference up by its text, and walk from the diagram down rather
than from a node up. Before:

```ts
import { parseClassDiagram } from '@nielspeter/eess-mermaid'

const ast = parseClassDiagram(text)
const targets = ast.relationships.map((r) => r.rhs.ref?.name)
```

After:

```ts
import { parseClassDiagram } from '@nielspeter/eess-mermaid'

const ast = parseClassDiagram(text)
const byName = new Map(ast.classes.map((c) => [c.name, c]))
const targets = ast.relationships.map((r) => byName.get(r.rhs.$refText)?.name)
```

A node's position has no replacement in this release.

#### A document's `root` is read-only (eess-md)

**Changeset:** `md-frozen-shared-tree`.

**What changed.** A document's `root` is the parsed tree, deep-frozen, and documents of the same
text may share it ([bug 0657](../work/bugs/fixed/0657-eess-md-copies-every-parsed-tree.md)). Each
document used to get its own mutable copy, and copying every tree was the largest part of eess-md's
own time. Reading it, `mdast-util-to-string`, `mdast-util-to-markdown` and `mdast-util-to-hast` work
as before.

**What you see.** A write to `doc.root`, including an mdast utility that transforms a tree in place
(`mdast-util-find-and-replace`, removing nodes during `unist-util-visit`, setting `node.data`),
throws in strict-mode code, and is lost without a word in sloppy-mode code:

```text
TypeError: Cannot add property data, object is not extensible
```

**What to write instead.** Copy the tree before you change it, and key a per-document cache by the
document, never by its `root`. Before:

```ts
import { corpus } from '@nielspeter/eess-md'

for (const doc of corpus({ roots: ['docs/**'] }).documents()) {
  doc.root.data = { path: doc.relPath }
}
```

After:

```ts
import { corpus } from '@nielspeter/eess-md'

for (const doc of corpus({ roots: ['docs/**'] }).documents()) {
  const root = structuredClone(doc.root)
  root.data = { path: doc.relPath }
}
```

#### A predicate's `test()` answers only elements eess-md can name (eess-md)

**Changeset:** `native-engine-md`.

**What changed.** A predicate eess-md exports (`sectionsNamed(…)`, `sectionsAtDepth(…)`, a combination
of them, …) is judged by the engine, which answers `test(element)` only for an element it can name: a
document `corpus().documents()` returned, and an element a `select()` of eess-md returned. An element
of a document's own lists (`doc.sections`, `doc.tables`, `doc.codeBlocks`) was answered on 0.22 and is refused now.

**What you see.** An `ArchConfigError` naming the predicate and what to write instead:

```text
eess-native declined rule "sectionsNamed()" (rule-kind-not-ported): sectionsNamed() asked of an element no select() of eess-md handed out: the engine judges it in a rule's plan. Put it in a rule over the elements you mean, on a builder that judges it (`<builder>(c).that().satisfy(sectionsNamed(…))`, such as `sections(c)` for a section), or ask test() of an element that builder's select() returned
```

An element whose selection holds another just like it is refused the same way, since which of them is
meant cannot be told.

**What to do.** Put the predicate in a rule over the elements you mean, on a builder that judges
it, where the engine judges it with the rest: `sections(c).that().satisfy(sectionsNamed('Received'))…`
in place of filtering `doc.sections` with `test()`. Or ask `test()` of the elements that builder's
`select()` handed out. A builder that does not judge a predicate refuses it by name.

#### A document's tree counts a byte order mark in its offsets (eess-md)

**Changeset:** `native-md-byte-order-mark`.

**What changed.** In a document that opens with a byte order mark (U+FEFF), every offset counts the
mark, as the document's text does: the `position.start.offset` and `position.end.offset` of each node
of `doc.root` are one more than on 0.22. Lines and columns did not move. 0.22's offsets were one short
of the text, so a slice taken at them started one character early.

**What you see.** Code that slices a document's text at a node's offsets now gets the node's own text,
and code that corrected for the mark (adding one where the text opens with U+FEFF) is now one past it.

**What to do.** Remove such a correction: slice at the offsets as they are.

#### Other removed names

**Changeset:** `native-removes-legacy-api`.

**What changed.** Each fails at load or compile time, naming it; none did anything the form named
does not.

- **eess-md:** the type `TableRowContext` is removed; write `MdRow`, which it was.
  `@nielspeter/eess-md/internal` no longer exports `unterminatedFence`, `SetAside` or
  `ParseMemoStats`.
- **eess-mermaid:** the command line no longer looks for `mermaidunit.config.ts` or
  `mermaidunit.config.js`. Rename the file `eess-mermaid.config.ts` or `eess-mermaid.config.js`.
- **eess:** `@nielspeter/eess/internal` no longer exports 14 names nothing in the family imports:
  `commentSuppressionNotice`, `suppressionNotice`, `SharedCliConfig`, `assertHomogeneous`,
  `kleene`, `negatedTest`, `negatedTwoValued`, `combinedTest`, `matcherOf`, `Door`,
  `nativeFiltered`, `nativeExecuted`, `NativeRunState` and `NativeFilterContext`. Nor does it export
  the 41 helpers the TypeScript engine shared through it, whose work the native kernel now
  does: `activeNotice`, `assertionLessViolation`, `bold`, `commentSuppressions`, `countDeclaredGlobs`, `cyan`, `dim`, `disambiguateIdentities`, `discoverIdentityRoot`, `discoverNamedRepository`, `escapeGitHub`, `evaluateConditions`, `globTextFault`, `gray`, `hashViolation`, `identityCollisions`, `isAnchored`, `isFaultPosition`, `isProjectRelative`, `isSilent`, `marksAssertsCardinality`, `normalizeIdentityText`, `notExistCondition`, `pathSuffixIndex`, `portableSubjectOf`, `portableTokens`, `recordCommentSuppression`, `recordEdgeCoverage`, `red`, `remedyRepeatsMessage`, `repoRelativeCorrection`, `resetDiffDisclosureForTests`, `resetIdentityCollisions`, `severityFor`, `toPortablePath`, `toPosix`, `undecidedViolations`, `uniqueByCondition`, `UNSUPPRESSABLE_MECHANISMS`, `walkFiles` and `yellow`. `/internal` is the family's plumbing, not API ([ADR-011](../adr/011-the-kernels-public-api-is-explicit.md)),
  but it was published, so its removals are named here too.

**What you see.** TypeScript says `has no exported member 'TableRowContext'`, and Node
`does not provide an export named` with the name. A run of `eess-mermaid` that only had the old
configuration file and named no rule file on its command line stops with:

```text
Error: No rule files specified. Pass rule files as arguments or set them in eess-mermaid.config.ts.
```

**What to write instead.** For `TableRowContext`, before:

<!-- eess-docs-code-skip: the removed type, which no longer compiles -->

```ts
import type { TableRowContext } from '@nielspeter/eess-md'
```

After:

```ts
import type { MdRow } from '@nielspeter/eess-md'
```

### Builds that go red without a code edit

#### No folder is frozen unless you name it

**Changeset:** `native-md-no-default-frozen`.

**What changed.** `corpus()` and `corpusFromText()` built without `frozen` used to freeze every
document under `**/completed/**` or `**/archived/**`. They now freeze nothing unless you name the
folder ([bug 0497](../work/bugs/fixed/0497-corpus-freezes-two-folder-names-by-default.md), [ADR-022](../adr/022-eess-mds-root-fixes-no-documents-shape.md)
clause 1). Those two names belong to one way of working; a project whose history lives elsewhere got
nothing frozen, and one whose `completed/` is not history got it frozen anyway.

**What you see.** Nothing is refused; the documents there are now live, so:

- `pointers(c).that().areLive().should().resolve()` examines their code pointers, and a pointer
  there to a file or line that has since moved is a finding;
- `links(c)….haveLiveTargets()` keeps a link into one, and `beLinkedBack()` asks one to link back;
- a rule over `.areFrozen()` selects nothing and fails with
  `this rule examined zero units. Find the cause before acting, …`.

**What to write instead.** Name the folders that hold your history. Name only the folders your
corpus holds: a named glob that marks none of its documents is refused
([bug 0499](../work/bugs/fixed/0499-corpus-does-not-check-its-frozen-globs.md)) with
`corpus frozen glob '**/archived/**' marks none of the corpus's 40 documents — correct the glob, or name it in expectEmptyFrozen if its folder holds no record yet. …`.

Before:

```ts
import { corpus, pointers } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**', 'work/**'] })
pointers(c).that().areLive().should().resolve().check()
```

After, the old reading kept for the folder this corpus has:

```ts
import { corpus, pointers } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**', 'work/**'], frozen: ['**/completed/**'] })
pointers(c).that().areLive().should().resolve().check()
```

A folder that holds no record yet is declared, not left out, so a record that lands there later is
read as history:

```ts
import { corpus } from '@nielspeter/eess-md'

const c = corpus({
  roots: ['docs/**', 'work/**'],
  frozen: ['**/completed/**', '**/archived/**'],
  expectEmptyFrozen: ['**/archived/**'],
})
```

If your `completed/` is not history, write nothing: its documents are now judged as live, which is
what you wanted.

A corpus whose documents depend on its input (the records a check writes out from a branch, a
test's `corpusFromText()`) holds a history folder for one input and not for another, and a fixed
declaration is refused for one of them: a glob in `frozen` alone where the input has no such
folder, the same glob in `expectEmptyFrozen` too where it has one (the declaration expires once its
glob marks a document). If nothing you run over that corpus reads whether a document is frozen
(`areLive()`, `areFrozen()`, `haveLiveTargets()`, `beLinkedBack()`, a document's `frozen`),
name no `frozen` there: freezing changes nothing else. Otherwise name the globs your corpus over the
whole tree names, which judges them, and declare empty the ones that mark none of this input's
paths:

```ts
import { corpus } from '@nielspeter/eess-md'

// The history folders, as the corpus over the whole tree names them.
const FROZEN = ['**/completed/**', '**/archived/**']

/** The records a branch changed, written under `scratch` at their repo-relative `paths`. */
export function branchRecords(scratch: string, paths: readonly string[]) {
  // Each glob is `**/<folder>/**`: it marks a record that sits in a folder of that name.
  const marks = (glob: string) =>
    paths.some((p) => p.split('/').slice(0, -1).includes(glob.slice(3, -3)))
  return corpus({
    roots: ['work/**'],
    cwd: scratch,
    frozen: FROZEN,
    expectEmptyFrozen: FROZEN.filter((glob) => !marks(glob)),
  })
}
```

#### A root with files but no Markdown is refused

**Changeset:** `native-md-root-without-markdown`.

**What changed.** A root that matches files but no Markdown document, beside a root that loads, is
refused, as a root that matches no file already was
([bug 0478](../work/bugs/fixed/0478-a-root-with-files-but-no-markdown-contributes-nothing-silently.md)).
Such a root contributed nothing and nothing said so.

**What you see.** A corpus whose `roots` list a code glob beside the documents, or a glob with a typo
in its extension: `corpus()` and `corpusFromText()` throw an `ArchConfigError`:

```text
corpus root 'src/**' matches files but no Markdown document — so every rule over this corpus would
judge less than you named. Correct the glob, remove the root, or name it in expectEmptyRoots if it is
empty on purpose.
```

**What to write instead.** Correct the glob, or remove the root. A root that holds no Markdown on
purpose is named in `expectEmptyRoots`. Before:

```ts
import { corpus } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**', 'src/**'] })
```

After:

```ts
import { corpus } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**', 'src/**'], expectEmptyRoots: ['src/**'] })
```

The declaration expires as before: once the root loads a document, it is refused until you remove
the name. A corpus whose every root loads nothing is not refused by this.

#### Exclusions that suppress every finding fail the rule

**Changeset:** `native-exclusions-that-suppress-every-finding`.

**What changed.** A rule whose `.excluding()` suppresses every violation it found fails, with an
unsuppressable configuration finding, unless the rule declares it with the new
`.expectAllExcluded()` ([bug 0233](../work/bugs/fixed/0233-an-exclusion-that-suppresses-every-violation-is-silent.md)).
Such a rule used to pass and say nothing, and a catch-all exclusion (`.excluding(/.+/)`) passed
whatever the code did. Every builder of the family has the declaration, so eess-md, eess-mermaid,
eess-gherkin and eess-crossvalidate rules meet it too.

**What you see.** An allow-list rule whose every current finding is an accepted exception, or any
rule whose exclusions grew to cover everything it finds, fails with:

```text
this rule found 2 violation(s) and its .excluding() suppressed every one of them, so its pass
reports nothing it found; an exclusion that matches everything would keep it passing whatever the
code does. If each excluded finding is an exception you accept, declare it with
.expectAllExcluded(); otherwise narrow the exclusions to the findings you mean to accept. Do not
suppress this finding.
```

**What to write instead.** If each excluded finding is an exception you accept, declare it after the
exclusions. A finding no exclusion matches still fails the rule. Before:

```ts
import { modules, project } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')
modules(p)
  .that()
  .resideInFolder('src/**')
  .should()
  .notImportFrom('**/legacy/**')
  .excluding(/\/src\/legacy-bridge\.ts$/)
  .check()
```

After:

```ts
import { modules, project } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')
modules(p)
  .that()
  .resideInFolder('src/**')
  .should()
  .notImportFrom('**/legacy/**')
  .excluding(/\/src\/legacy-bridge\.ts$/)
  .expectAllExcluded()
  .check()
```

If an exclusion matches more than you meant, narrow it instead. A rule that finds nothing, or whose
exclusions leave a finding, is not affected. `silent()` does not stand in for the declaration. A string
is compared whole with a finding's element, its file (an absolute path) and its message, so one file is
excluded by a pattern at the end of its path, as above.

#### A body finding names its line, so a waiver above the declaration no longer covers it

**Changeset:** `native-fixes-copied-stock-bugs`.

**What changed.** The finding of `notContain`, `useInsteadOf` and the `no…` body conditions on
`classes()` and `functions()` carries the line its message names, as the `modules()` variant always
did ([bug 0304](../work/bugs/fixed/0304-a-body-finding-points-at-the-declaration-not-the-read.md)). It
carried the class's or the function's own line, so an editor, a GitHub annotation or an agent opened
the declaration, not the code at fault.

**What you see.** A single-line `// eess-exclude <rule-id>: <reason>` covers the line after it.
Written above the class or function, it covered the finding's old line and covers nothing now. The
finding fails the build, and eess prints on stderr:

```text
[eess] Exclusion comment for 'no-parse-int' at src/count.ts:1 suppressed nothing. It may be stale,
or out of reach: a single-line directive covers only the NEXT line. eess-exclude-start/-end covers a
region instead.
```

The finding's message does not change (`readCount contains call to 'parseInt' at line 4`); its
location moves from line 2 to line 4. A baseline is not affected: it keys a body finding by its
identity, not its line.

**What to write instead.** Move the waiver above the offending line, or fence the body. Before, for
a rule `functions(p).should().notContain(call('parseInt')).rule({ id: 'no-parse-int' })`:

```ts
// eess-exclude no-parse-int: the wire format sends counts as text
export function readCount(raw: string): number {
  const trimmed = raw.trim()
  return parseInt(trimmed)
}
```

After, the waiver above the line it is about:

```ts
export function readCount(raw: string): number {
  const trimmed = raw.trim()
  // eess-exclude no-parse-int: the wire format sends counts as text
  return parseInt(trimmed)
}
```

Or, to waive every finding of that rule in the body, a region:

```ts
// eess-exclude-start no-parse-int: the wire format sends counts as text
export function readCount(raw: string): number {
  const trimmed = raw.trim()
  return parseInt(trimmed)
}
// eess-exclude-end
```

The same changeset fixes five other answers of eess-ts; see
[Findings that can change](#findings-that-can-change).

#### The smells order their texts by code unit

**Changeset:** `native-ts-smells-code-unit-order`.

**What changed.** `smells.duplicateBodies()` orders the varying axes its message lists, and
`smells.inconsistentSiblings().groupByFolder()` orders its folders, by UTF-16 code unit, the order
eess already uses wherever a sort reaches a message or a baseline identity. Both sorted with
`localeCompare` under the machine's default locale and ICU build, so one project gave a different
message on another machine (`LANG`, `LC_ALL`) or under another Node.

**What you see.** Where two axes vary as often, an upper-case text now comes before a lower-case
one, and a letter with an accent after the plain letters. The message lists the first three axes, so
which three it shows can change too:

```text
before: parseOrder (src/order.ts:3) is 92% similar to parseInvoice (src/invoice.ts:3) — 4 varying axes: order -> invoice, Order -> Invoice, …
after:  parseOrder (src/order.ts:3) is 92% similar to parseInvoice (src/invoice.ts:3) — 4 varying axes: Order -> Invoice, order -> invoice, …
```

A baseline entry keyed on such a message (`element::message`) stops matching, so the finding it
recorded fails as a new one.

**What to write instead.** No code edit: record the baseline again with `eess-ts baseline`. The rule
itself stays as it was, before and after:

```ts
import { project, smells } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')
smells.duplicateBodies(p).inFolder('**/parsers/**').minLines(8).warn()
```

#### A section answers to the name a reader sees

**Changeset:** `native-md-section-names-as-seen`.

**What changed.** A section answers to the name a reader sees as well as to its name as written
([bug 0681](../work/bugs/fixed/0681-a-heading-written-with-markup-is-named-with-its-markup.md)).
`` ## `Context` ``, `## <a id="ctx"></a>Context` and `## Context <!-- note -->` are each the section
`Context` for `haveSection`, `areNamed`, `areInSection`, `haveSubsection`, a field or a table read in
a named section (`haveTable`, `matchTableRows`, `inSections`), and the ADR preset's Enforcement
table. Only the name as written matched: `haveSection('Context')` reported
`missing section "Context"` for a section the reader sees, and
`sections(c).that().areNamed('Context').should().notExist()` examined nothing and passed. A
section's `name`, its `sectionPath` and every name a finding or a view carries are unchanged, still
the text as written.

**What you see.** A rule that names a section now finds the ones written with markup. A `notExist()`
rule can report a section it passed over, for a heading `` ## `Context` `` on line 3:

```text
docs/adr.md:3 should not exist
```

and a `missing section "Context"` finding for such a heading goes away.

**What to write instead.** Nothing, where the new finding is right: remove or rename the section the
rule forbids. A rule that named the section with its markup to reach it still matches, and can name
it as a reader sees it. Before:

```ts
import { corpus, docs } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**'] })
docs(c).should().haveSection('`Context`').check()
```

After:

```ts
import { corpus, docs } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**'] })
docs(c).should().haveSection('Context').check()
```

#### Slices whose globs share a file are refused

**Changeset:** `native-ts-overlapping-slices`.

**What changed.** A slice rule whose `assignedFrom()` globs give one file to two slices fails with a
configuration finding, as do `layeredArchitecture()` and `boundaries()` over such layers
([bug 0685](../work/bugs/fixed/0685-overlapping-slice-globs-silently-empty-a-slice.md)). A file
belongs to the first slice whose glob matches it, so a later slice whose glob matches it too never
holds it, and a rule over that slice passed over its dependencies: `{ all: 'src/**', inner:
'src/a/b/**' }` left `inner` empty and `respectLayerOrder('inner', 'all')` passed, where the same
globs in the other order reported the violation. The rule's other findings are reported beside it.

**What you see.** The finding names each pair of slices, their globs, how many files both match and
one of them, in either key order:

```text
assignedFrom(...) gives a file to more than one slice: a file belongs to the first slice whose glob matches it, so a later slice whose glob matches it too never holds it, and what the rule checks depends on the order of the keys. "inner" ("src/a/b/**") matches 2 files that "all" ("src/**") holds, e.g. src/a/b/x.ts.
Fix: Make the globs disjoint, so each file matches one slice's glob: narrow the broader glob (an extglob such as "src/!(inner)/**" leaves a folder out), or merge the two slices.
```

**What to write instead.** Make the globs disjoint: narrow the broader glob, or merge the two
slices. A definition whose globs match disjoint files reads as before. Before:

```ts
import { project, slices } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')
slices(p)
  .assignedFrom({ all: 'src/**', inner: 'src/a/b/**' })
  .should()
  .respectLayerOrder('inner', 'all')
  .check()
```

After:

```ts
import { project, slices } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')
slices(p)
  .assignedFrom({ outer: 'src/!(a)/**', inner: 'src/a/b/**' })
  .should()
  .respectLayerOrder('inner', 'outer')
  .check()
```

#### A path glob reads a path by its names from the roots

**Changeset:** `native-path-glob-names`.

**What changed.** A path glob reads a path by its names, and those names now come from its roots
only: the tsconfig's directory, the repository root, and, for a `'**/'`-led glob, each root's own
folder name ([How a path glob is matched](./core-concepts.md#how-a-path-glob-is-matched)). The
folders your checkout sits under are no name: a file's absolute path counts only for a file outside
every root the glob reads, or for an absolute glob. A leading `!` negates over all the names: `'!g'`
holds where `g` matches none of them. 0.22 read every file's absolute path too and negated each name
alone, so a verdict could depend on where the project was checked out. This holds for every path
glob (`resideInFile`, `resideInFolder`, `havePathMatching`, the presets' `include`, slices, the
smells' `inFolder` and `ignorePaths`, eess-crossvalidate's `scope`) and for import targets alike
(`importFrom`, `notImportFrom`, `onlyImportFrom`, `dependOn`, `onlyHaveTypeImportsFrom`: the
resolved file by these names, and a bare specifier as written).

**What you see.**

- **A negated folder glob now excludes.** No absolute path starts with `src/`, so in 0.22 `'!src/**'` held for
  every path and excluded nothing. It now holds only outside the project's `src/`:
  `modules(p).that().resideInFolder('!src/**')` selects the modules outside `src/`. Over a project
  whose code all lives there it selects none, and a rule such as
  `.should().notImportFrom('**/legacy/**')` fails, where it passed over every module (the reason
  after the dash says what the disk holds):

  ```text
  This rule's selector reside in folder matching "!src/**" can never match anything in this project, so it has no subjects and cannot fail — this path exists but contains no TypeScript. Correct the glob, or remove the rule. …
  ```

- **A checkout's ancestors no longer match.** In a checkout at `~/work/app`,
  `resideInFile('**/work/**')` selected every file, and in one at `~/shared/app`,
  `onlyImportFrom('**/shared/**')` allowed every import. Neither glob names a folder inside the
  repository, so the first now selects nothing and fails as above, and the second reports each
  import outside a `shared/` folder of the repository.
- **A negated glob answers the same wherever the project sits.** `'!**/deep/**'` excluded `deep/`
  only where no folder above the project began with a dot (`**` does not cross one). It now
  excludes it everywhere: eess-crossvalidate's `scope: '!**/deep/**'` no longer matches a diagram
  class to a class under `deep/` in a checkout under `~/.cache/`.
- **A dead negated folder glob is told it matches nothing**, as `'!**/src/**'` always was, not that
  it "matches a FILE but is used where a directory is read".

**What to write instead.** A `'!'` glob you wrote to leave a folder out now does: keep it. A glob
that named a folder above the repository names the folder inside it instead, or is an absolute glob
if the place on disk is what you mean. Before, a rule scoped by the folder the checkout sits in:

```ts
import { modules, project } from '@nielspeter/eess-ts'

// checked out at ~/work/app: every module was in scope
const p = project('tsconfig.json')
modules(p).that().resideInFile('**/work/**').should().notImportFrom('**/legacy/**').check()
```

After, named from the repository:

```ts
import { modules, project } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')
modules(p).that().resideInFile('**/src/**').should().notImportFrom('**/legacy/**').check()
```

## Findings that can change

These are not breaking, but a rule can report a finding it did not before, or stop reporting one.
Each is the right answer where the old one was wrong; none needs a code edit unless it names one.

- **eess-ts** (`native-fixes-copied-stock-bugs`, with the waiver change above):
  - `export * as ns from`, and `export { ns }` of `import * as ns`, are judged by uses of `ns`:
    `noUnusedExports()` reports such an export where nothing imports, re-exports or reads
    `ns`, and no longer where something does.
  - An ES module's imports resolve as TypeScript resolves them under `node16` and `nodenext` (an
    `.mts` file, or a `.ts` file of a `"type": "module"` package), and a `.cts` file's in CommonJS
    mode. Every rule over imports follows.
  - A CommonJS module's exports are judged whatever rule asks first: they came and went with rule
    order.
  - A `.json` module of several values is searched value by value: an `expression()` or `comment()`
    search of one failed the rule file with `Debug Failure. False expression.`.
  - A structural condition handed to `functions()`, `calls()` or `jsxElements()` (`notExist`,
    `beExported`, `conditionHaveNameMatching`, `conditionResideInFile`, `conditionResideInFolder`
    from the package root) is refused with an `ArchConfigError` naming the function's own condition
    to use (`functionNotExist()`, …). It threw `node?.getKind is not a function`.
- **eess-md:**
  - A table inside a list item or a blockquote is one of the document's tables
    ([bug 0292](../work/bugs/fixed/0292-a-table-nested-in-a-list-never-reaches-the-model.md)):
    `rows()`, `matchTableRows`, `haveTable`, `haveTableRowsSatisfying` and `adrEnforcement` read it.
    Expect findings on its rows, and an ADR whose only Enforcement table is quoted no longer reported
    as having none.
  - `honestyAtClose` reports `ledger/state-outside-header` for a record whose header holds no
    `State:` line while a later line does
    ([bug 0120](../work/bugs/fixed/0120-no-state-and-cannot-find-it-are-the-same-answer.md)). Move
    the line into the header, above the second `##` heading; list a document that is not a record in
    `boardFiles`.
  - `adrEnforcement`'s `adr/citations-resolve` no longer reads `` `it.skip` ``, `` `process.env` ``
    or `` `1.2` `` in a Mechanism cell as a missing file
    ([bug 0447](../work/bugs/fixed/0447-adr-enforcement-reads-a-dotted-name-as-a-file.md)). A
    caller that turned `verifyCitations` off for those false reports can turn it back on.
  - In a document that opens with a byte order mark, offsets count the mark: an escaped
    `\[x]` is text, not a task box, and a link's text is the link's. `doc.root`'s offsets move too,
    a break: [its section above](#a-document-s-tree-counts-a-byte-order-mark-in-its-offsets-eess-md).
  - Under `mentions(c, { pattern, keepBackticks: true })`, a mention eess-md cannot read is shown to
    a predicate with its `codeGroups` unknown, as its `inCode`, `link` and `span` already are
    ([bug 0679](../work/bugs/fixed/0679-a-predicate-on-codegroups-silently-drops-an-unread-mention.md)):
    a predicate that reads `codeGroups` there cannot judge the mention, and the rule reports it as
    unread where it examined nothing and passed.
  - A `cwd` that is an empty text is refused: `corpus({ cwd: '' })` in eess-md, and
    `files({ cwd: '' })` and the corpus eess-crossvalidate loads, throw
    `… cwd is an empty text, which names no folder: give the folder, or leave it out for the working directory`
    where they read nothing. Give the folder, or leave `cwd` out for the working directory. A
    folder whose name is not UTF-8 is now read by its bytes, where it was passed over without a
    word.
  - A bare `www.` address is read as a link only at the start of a line, after whitespace, or after
    `*`, `_`, `~`, `(`, `[` or `]`, as the GFM autolink grammar eess-md's parser follows has it
    ([bug 0719](../work/bugs/fixed/0719-the-1-0-page-does-not-say-a-www-link-after-a-quote-is-no-longer-read.md)).
    0.22 also read one after any other punctuation: a quote mark (`"www.example.com"`), a single or
    curly quote, a colon (`see:www.example.com`) or `<`, each as an external link at line 0. Those are
    no longer links, so a count of links, or a rule over external links, can see fewer. Where the
    address should stay a link, write its scheme (`"https://www.example.com"`) or an angle-bracket
    autolink (`<https://www.example.com>`).
- **eess-ts smells:** `smells.duplicateBodies()` no longer reports call sites of one shared helper
  as copies when all they share is the helper's interface
  ([bug 0229](../work/bugs/fixed/0229-a-call-site-whose-arguments-carry-logic-reads-as-copy-paste.md)).
- **Waivers:** a `.ts`, `.mts` or `.cts` file's `// eess-exclude` waivers are read behind a parse of
  the file as TypeScript
  ([bug 0668](../work/bugs/fixed/0668-a-ts-file-is-masked-as-tsx-and-a-waiver-after-a-generic-arrow-is-lost.md)).
  A generic arrow or a type assertion swallowed every waiver after it; those waivers now apply, and
  a finding they cover passes.
- **`check --watch`** re-runs when a folder is moved into, out of or within a watched directory, and
  after an editor saves a watched file by renaming a new one over it
  ([bug 0676](../work/bugs/fixed/0676-watch-misses-folder-moves-and-edits-after-an-atomic-rule-save.md)).
- **A rule with more violations than a call takes arguments** is reported, where it failed with
  `RangeError: Maximum call stack size exceeded`
  ([bug 0667](../work/bugs/fixed/0667-crosslayer-overflows-the-stack-on-two-large-layers.md)).
- **An engine fault fails only its own rule.** A fault in the engine is reported on the rule it
  happened in, as `eess-native faulted on rule "…" (panic): …`, a failure against eess, not against
  your code. The rules after it are judged by a fresh engine, which loads their project or corpus
  again.

## Not breaking

- **eess-md:** `mentions(…).should().appearInTheCitedFile()` reports a named code reference whose
  cited file no longer holds the name, and `mentions(c, { pattern, keepBackticks: true })` reads
  inline code with its backticks kept and gives each mention `codeGroups`
  ([Markdown](./markdown.md)). The parse memo holds a corpus larger than 2^24 characters, so a
  second corpus over the same files parses nothing again.
- **eess:** `withSourceEmpty(loadedNothing, receipt)` on `@nielspeter/eess/internal`, which
  `correspondence()` and eess-crossvalidate's presets use; no finding or receipt changes.
- **eess:** `TerminalBuilder` and `RuleBuilder` are documented as no extension contract: they stay
  exported for eess's own dialects, and a builder written outside eess that subclasses them is not
  supported.
- **New API:** `.expectAllExcluded()` on every builder, above.
- **Documentation only:** `CorpusOptions.ignore` says what it does: an ignored path is not loaded as
  a document and stays in `fileIndex`.
- **Comments only:** two waivers in eess's own source that suppressed nothing are removed.

## Every changeset in this release

Every package's changeset is `major`, so `changeset version` takes each package to 1.0.0; a changeset
that declares `none` ships nothing. The **breaking** ones are marked, and each has its section above.

| changeset                                       | packages                    | bump  | what changes                                                                      | record                                                                                                       |
| ----------------------------------------------- | --------------------------- | ----- | --------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| `native-engine-kernel`                          | all six                     | major | **Breaking:** the kernel loads the library from `@nielspeter/eess-binding`        |                                                                                                              |
| `native-engine-ts`                              | eess-ts                     | major | **Breaking:** rules are judged by the native engine; the ts-morph engine is gone  |                                                                                                              |
| `native-engine-md`                              | eess-md                     | major | **Breaking:** documents are parsed and judged natively; nine dependencies dropped |                                                                                                              |
| `native-engine-mermaid`                         | eess-mermaid                | major | **Breaking:** diagrams are parsed natively; the parser hands back plain objects   |                                                                                                              |
| `native-engine-gherkin`                         | eess-gherkin                | major | **Breaking:** feature files are judged by the native engine                       |                                                                                                              |
| `native-engine-crossvalidate`                   | eess-crossvalidate          | major | **Breaking:** presets are judged by the native engine                             |                                                                                                              |
| `native-removes-deprecated-aliases`             | eess-ts                     | major | **Breaking:** the eleven deprecated aliases are removed                           |                                                                                                              |
| `native-removes-legacy-api`                     | all six                     | major | **Breaking:** legacy names and compatibility copies are removed                   |                                                                                                              |
| `md-frozen-shared-tree`                         | eess-md                     | major | **Breaking:** a document's `root` is read-only                                    | [bug 0657](../work/bugs/fixed/0657-eess-md-copies-every-parsed-tree.md)                                      |
| `native-md-no-default-frozen`                   | eess-md                     | major | **Breaking:** no folder is frozen unless you name it                              | [bug 0497](../work/bugs/fixed/0497-corpus-freezes-two-folder-names-by-default.md)                            |
| `native-md-root-without-markdown`               | eess-md                     | major | **Breaking:** a root with files but no Markdown is refused                        | [bug 0478](../work/bugs/fixed/0478-a-root-with-files-but-no-markdown-contributes-nothing-silently.md)        |
| `native-exclusions-that-suppress-every-finding` | all six                     | major | **Breaking:** exclusions that suppress every finding fail the rule                | [bug 0233](../work/bugs/fixed/0233-an-exclusion-that-suppresses-every-violation-is-silent.md)                |
| `native-fixes-copied-stock-bugs`                | eess-ts, eess               | major | **Breaking:** a body finding names its line, and five other fixes                 | [bug 0304](../work/bugs/fixed/0304-a-body-finding-points-at-the-declaration-not-the-read.md)                 |
| `native-ts-smells-code-unit-order`              | eess-ts                     | major | **Breaking:** the smells order their texts by code unit                           |                                                                                                              |
| `native-md-section-names-as-seen`               | eess-md                     | major | **Breaking:** a section answers to the name a reader sees                         | [bug 0681](../work/bugs/fixed/0681-a-heading-written-with-markup-is-named-with-its-markup.md)                |
| `native-ts-overlapping-slices`                  | eess-ts                     | major | **Breaking:** slices whose globs share a file are refused                         | [bug 0685](../work/bugs/fixed/0685-overlapping-slice-globs-silently-empty-a-slice.md)                        |
| `native-path-glob-names`                        | eess-ts, eess-crossvalidate | major | **Breaking:** a path glob reads a path by its names from the roots                |                                                                                                              |
| `md-appear-in-the-cited-file`                   | eess-md                     | major | `mentions(…).should().appearInTheCitedFile()`                                     | [plan 0648](../work/plans/completed/0648-md-a-code-reference-still-appears-in-its-file.md)                   |
| `md-keep-backticks`                             | eess-md                     | major | `mentions(…, { keepBackticks: true })` and a mention's `codeGroups`               | [plan 0647](../work/plans/completed/0647-md-a-mention-reading-that-keeps-backticks.md)                       |
| `kernel-with-source-empty`                      | eess, eess-crossvalidate    | major | `withSourceEmpty()` on `@nielspeter/eess/internal`                                | [plan 0652](../work/plans/completed/0652-the-empty-source-helper-moves-into-the-kernel.md)                   |
| `md-parse-memo-holds-a-corpus`                  | eess-md                     | major | the parse memo holds a corpus larger than 2^24 characters                         | [bug 0666](../work/bugs/fixed/0666-the-parse-memo-reuses-nothing-once-a-corpus-outgrows-it.md)               |
| `native-drops-a-faulted-handle`                 | eess                        | major | an engine fault fails its own rule, not every rule after it                       |                                                                                                              |
| `native-builders-no-extension-contract`         | eess                        | major | `TerminalBuilder` and `RuleBuilder` are no extension contract                     | [ADR-025](../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)                       |
| `native-md-nested-tables`                       | eess-md                     | major | a table in a list item or a blockquote is read                                    | [bug 0292](../work/bugs/fixed/0292-a-table-nested-in-a-list-never-reaches-the-model.md)                      |
| `native-md-state-outside-header`                | eess-md                     | major | `honestyAtClose` reports a state line outside the header                          | [bug 0120](../work/bugs/fixed/0120-no-state-and-cannot-find-it-are-the-same-answer.md)                       |
| `native-md-unread-code-groups`                  | eess-md                     | major | a predicate cannot read an unread mention's `codeGroups`                          | [bug 0679](../work/bugs/fixed/0679-a-predicate-on-codegroups-silently-drops-an-unread-mention.md)            |
| `native-empty-cwd-refused`                      | eess-md, eess-crossvalidate | major | a `cwd` that is an empty text is refused                                          |                                                                                                              |
| `native-md-adr-dotted-names`                    | eess-md                     | major | `adrEnforcement` no longer reads a dotted name as a cited file                    | [bug 0447](../work/bugs/fixed/0447-adr-enforcement-reads-a-dotted-name-as-a-file.md)                         |
| `native-md-byte-order-mark`                     | eess-md                     | major | offsets in a document that opens with a byte order mark                           | [bug 0669](../work/bugs/fixed/0669-a-byte-order-mark-puts-every-source-slice-one-character-early.md)         |
| `native-md-ignore-documented`                   | eess-md                     | major | `CorpusOptions.ignore` documents what it does                                     | [bug 0673](../work/bugs/0673-corpus-ignore-says-its-folders-are-never-walked-and-they-are.md)                |
| `native-ts-duplicate-call-sites`                | eess-ts                     | major | `duplicateBodies()` no longer pairs call sites of one helper                      | [bug 0229](../work/bugs/fixed/0229-a-call-site-whose-arguments-carry-logic-reads-as-copy-paste.md)           |
| `native-ts-waiver-mask`                         | eess-ts                     | major | a `.ts` file's waivers are read behind a TypeScript parse                         | [bug 0668](../work/bugs/fixed/0668-a-ts-file-is-masked-as-tsx-and-a-waiver-after-a-generic-arrow-is-lost.md) |
| `native-watch-moves-and-atomic-saves`           | eess, eess-ts, eess-mermaid | major | `check --watch` sees moved folders and atomic saves                               | [bug 0676](../work/bugs/fixed/0676-watch-misses-folder-moves-and-edits-after-an-atomic-rule-save.md)         |
| `native-many-violations`                        | eess, eess-ts               | major | a rule with more violations than a call takes arguments is reported               | [bug 0667](../work/bugs/fixed/0667-crosslayer-overflows-the-stack-on-two-large-layers.md)                    |
| `native-dead-waivers`                           | eess, eess-ts               | none  | two waivers in eess's own source that suppressed nothing are removed              | [bug 0177](../work/bugs/0177-the-load-bearing-waiver-check-covers-one-rule-of-four.md)                       |

## Not changed

- Every finding, verdict and exit code this page does not name is 0.22's.
- No rule, option or preset is removed beyond the names this page lists. The only new API is
  `.expectAllExcluded()`, `appearInTheCitedFile()`, `keepBackticks` with `codeGroups`, and
  `withSourceEmpty()`.
- Upgrading from a release before 0.22: read [Migrating to 0.22](./migrating-to-0.22.md) and the
  pages before it first.
