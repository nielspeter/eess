# Violation Reporting

When an architecture rule fails, eess-ts produces rich violation messages with code frames, file paths, line numbers, and optional context about why the rule exists and how to fix it.

## What You See

A violation includes:

1. **Rule ID** (if provided via `.rule()`)
2. **Violation message** -- what was found and why it's wrong
3. **File path and line number** -- exact location
4. **Code frame** -- surrounding source code with the violating line highlighted
5. **Why** -- reason the rule exists (from `.because()` or `.rule({ because })`)
6. **Fix** -- suggested remediation (from `.rule({ suggestion })`)
7. **Docs** -- link to documentation (from `.rule({ docs })`)

Example output:

```
Architecture Violation [1 of 1]

  Rule: repo/typed-errors — Classes extending 'BaseRepository' should not contain new 'Error'

  WebhookRepository.findById contains new 'Error' at line 42
  src/repositories/webhook.repository.ts:42 — WebhookRepository.findById

    41 |     if (!result) {
  > 42 |       throw new Error(`Webhook '${id}' not found`)
    43 |     }

  Why: Generic Error loses context and prevents consistent error handling
  Fix: Replace new Error(msg) with new NotFoundError(entity, id)
  Docs: https://example.com/adr/011#error-handling
```

## `.check()` vs `.warn()`

### `.check()`

Throws an `ArchRuleError` when violations are found. The test fails, CI blocks the PR.

```typescript
classes(p).that().extend('BaseRepository').should().notContain(call('parseInt')).check()
```

### `.warn()`

Logs violations to stderr but does not throw. The test passes. Use for advisory rules.

```typescript
classes(p).that().haveDecorator('Deprecated').should().notExist().warn()
```

### A rule must assert something

A rule that never states a condition is a configuration finding — it fails, on every terminal, with the remedy for its particular shape:

```typescript
// ❌ fails: reached .should(), no condition follows
functions(p)
  .that()
  .haveNameMatching(/^parse/)
  .should()
  .check()

// ❌ fails: `areAsync` is a predicate, so nothing after .should() is asserted
functions(p)
  .that()
  .haveNameMatching(/^parse/)
  .should()
  .areAsync()
  .check()

// ❌ fails: `areAsync` narrowed the selection AFTER the condition was stated,
//    so `notExist` was checked against an empty set and held vacuously
functions(p)
  .that()
  .haveNameMatching(/^parse/)
  .should()
  .notExist()
  .areAsync()
  .check()

// ❌ fails: never reached .should()
functions(p)
  .that()
  .haveNameMatching(/^parse/)
  .check()

// ❌ fails: the last old folder was renamed, so `old` is empty and nothing is forbidden
const old = readdirSync('src/features').filter((name) => name.startsWith('old-'))
slices(p)
  .matching('src/features/*/')
  .should()
  .notDependOn(...old)
  .check()

// ✅ asserts something
functions(p)
  .that()
  .haveNameMatching(/^parse/)
  .should()
  .notExist()
  .check()
```

A rule with no condition selects some code and then asserts nothing about it, so it can never fail — and a suite full of them reports coverage it does not have. The finding names which of those shapes you wrote and what to add.

The third example is the one worth studying, because it does not look broken. Predicates filter and conditions assert; a predicate written **after** `.should()` still filters, so it narrows the set the conditions are evaluated over — and if that leaves nothing, every condition holds vacuously. The rule's own description reads as if it were deliberate (`that have name matching /^parse/ and are async should not exist`), which is why nobody goes looking. Its remedy is to move the predicate, not to add a condition: it already has one.

A condition that forbids what a list names, and is given **an empty list**, is told of too, also where the rule has other conditions: `notImportFrom()`, `onlyHaveTypeImportsFrom()`, `notDependOn()` and `respectLayerOrder()`, and of a GraphQL schema `haveFields()` and `acceptArgs()`. Where the list is rightly empty for now, leave the condition out while it is, and the whole rule if it has no other: `if (old.length > 0)`. A condition that _allows_ a list, as `onlyImportFrom()`, is another matter: with an empty one it allows nothing, and finds every import.

**There is no opt-out.** Not `.warn()`, not `.asSeverity('warn')`, not `.excluding()`, not baseline, not diff-aware mode. If a rule is a placeholder, delete it or leave it commented out; if it is generated from configuration, skip generating it when there is nothing to assert. A rule that is present and green is a claim that something is checked.

Run [`eess-ts doctor`](/cli#doctor-—-diagnose-rules) to find these across a whole rule set without evaluating their conditions.

### When to Use Which

| Scenario                                  | Method                                                         |
| ----------------------------------------- | -------------------------------------------------------------- |
| Hard constraint the team agreed on        | `.check()`                                                     |
| Aspirational rule being gradually adopted | `.warn()`                                                      |
| New rule with many existing violations    | `.warn()` or use [baseline mode](/core-concepts#baseline-mode) |
| Deprecated code tracking                  | `.warn()`                                                      |

## Rule Metadata with `.rule()`

When a rule fails, developers need to know not just what broke but why it exists and how to fix it. The `.rule()` method attaches structured metadata -- ID, rationale, fix suggestion, and docs link -- that appears directly in violation output. This turns cryptic failures into actionable guidance.

Attach context to any rule:

```typescript
classes(p)
  .that()
  .extend('BaseRepository')
  .should()
  .notContain(newExpr('Error'))
  .rule({
    id: 'repo/typed-errors',
    because: 'Generic Error loses context and prevents consistent error handling',
    suggestion: 'Replace new Error(msg) with new NotFoundError(entity, id)',
    docs: 'https://example.com/adr/011#error-handling',
  })
  .check()
```

All fields are optional:

| Field        | Description            | Shown in output as            |
| ------------ | ---------------------- | ----------------------------- |
| `id`         | Unique rule identifier | `Rule: repo/typed-errors — …` |
| `because`    | Why the rule exists    | `Why: ...`                    |
| `suggestion` | How to fix a violation | `Fix: ...`                    |
| `docs`       | Link to documentation  | `Docs: ...`                   |

### `.because()` Shorthand

For simple reasons without the full `.rule()` object:

```typescript
classes(p)
  .that()
  .extend('BaseRepository')
  .should()
  .notContain(call('parseInt'))
  .because('BaseRepository provides extractCount() for safe type coercion')
  .check()
```

## Excluding Intentional Violations

Not every rule violation is a bug. Some code legitimately needs to break a general rule -- a wrapper that constructs `URLSearchParams`, a legacy adapter that calls `parseInt`. Exclusions let you suppress these known-good violations permanently while keeping the rule enforced everywhere else. Unlike baseline mode (which tracks temporary debt), exclusions are for code that is correct as-is.

Some violations are intentional -- they'll never be "fixed" because the code is correct. Use exclusions to suppress them while keeping the rule enforced for everything else.

### Chain-level exclusion

Suppress specific violations in the rule definition. Patterns match against the violation's **element name**, **file path**, or **message**:

```typescript
// Match by element name
functions(p)
  .that()
  .resideInFolder('**/wrappers/**')
  .should()
  .notContain(newExpr('URLSearchParams'))
  .excluding('Asset.getImageUrl', 'Environment.sync')
  .check() // enforced — the two excluded findings are suppressed, any other fails the rule
```

```typescript
// Match by file path (useful for defineCondition violations)
functions(p)
  .should()
  .satisfy(routeMustHavePreHandler())
  .excluding(/images\.ts/, /platform\/index\.ts/)
  .check()
```

```typescript
// Match by message content
classes(p)
  .should()
  .notContain(call('parseInt'))
  .excluding(/LegacyRepo/, /extractCount/)
  .check()
```

Supports exact strings and regex patterns. String matching is exact (`===`). Use regex for partial matching.

Patterns are tested against three fields — the first match wins:

- `violation.element` — qualified name like `MyService.doWork`, `Config.constructor`, or `handler` (for standalone functions). Inner AST nodes (e.g., `AsExpression`) are resolved to their nearest enclosing class/method/function.
- `violation.file` — absolute file path
- `violation.message` — full violation description

If an exclusion pattern matches zero violations, a warning is emitted to help detect stale exclusions after renames.

**Exclusions that suppress every finding fail the rule** unless it declares
`.expectAllExcluded()` ([bug 0233](../work/bugs/fixed/0233-an-exclusion-that-suppresses-every-violation-is-silent.md)).
A rule whose exclusions leave none of its findings reports nothing it found, and a catch-all
(`.excluding(/.+/)`) would keep it passing whatever the code does, so the rule fails with an
unsuppressable configuration finding:

```text
this rule found 2 violation(s) and its .excluding() suppressed every one of them, so its pass
reports nothing it found; an exclusion that matches everything would keep it passing whatever the
code does. If each excluded finding is an exception you accept, declare it with
.expectAllExcluded(); otherwise narrow the exclusions to the findings you mean to accept. Do not
suppress this finding.
```

An allow-list rule, whose every current finding is an accepted exception, declares it after its
exclusions; a finding no exclusion matches still fails the rule, and `silent()` does not stand in
for the declaration:

```typescript
modules(p)
  .that()
  .resideInFolder('src/**')
  .should()
  .notImportFrom('**/legacy/**')
  .excluding('src/legacy-bridge.ts')
  .expectAllExcluded()
  .check()
```

A rule that finds nothing, or whose exclusions leave a finding, is not affected.

### Inline exclusion comments

Inline comments let you suppress a violation directly in the source file, right next to the code. This is better than chain-level exclusions when the exception is tightly coupled to a specific line -- it survives renames and moves with the code during refactors.

Exclude at the code level -- the exclusion moves with the code:

```typescript
async getImageUrl() {
  // eess-exclude sdk/no-manual-urlsearchparams: builds image transform URL, not list pagination
  const params = new URLSearchParams()  // <- not flagged
}
```

It covers the next line, so write it above the line the finding names, not above the method.

Block exclusions cover a range of lines:

```typescript
// eess-exclude-start sdk/no-manual-urlsearchparams: image URL builder
async getImageUrl() {
  const params = new URLSearchParams()
  return params.toString()
}
// eess-exclude-end
```

Between two JSX tags, write it in braces, as every comment there:

```tsx
<Toolbar>
  {/* eess-exclude ui/no-raw-button: the print dialog opens only from a native button */}
  <button onClick={print}>Print</button>
</Toolbar>
```

It covers the line after its braces close, so write it on a line of its own, above the element; its reason may run over several lines. A region goes from
`{/* eess-exclude-start <id>: <reason> */}` to `{/* eess-exclude-end */}`. `// eess-exclude …` between
two tags is text on the page, and waives nothing. Before an attribute, and before the first tag behind
`return (`, write `//`: no other `/* … */` is read as a waiver, for it may only speak of one.

Multiple rule IDs on one line:

```typescript
// eess-exclude rule-a, rule-b: shared reason for both rules
doSomething()
```

Requires a `.rule({ id })` -- exclusion comments reference the rule by ID.
Requires a reason -- a comment with no reason waives nothing for the build: the rule it names fails
on the comment itself ("This exclusion states no reason"), in every dialect, and nothing waives that.

**Where a directive is read at all.** Only in files whose comments the kernel is given: JavaScript
and TypeScript (including Vue and Svelte) and Markdown, which it lexes itself, and Python, whose
comments eess-py lends it ([ADR-012](../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)). In a
`.py` file a directive is a `#` comment, alone on the line above the finding, and
`# eess-exclude-start <id>: <reason>` to `# eess-exclude-end` waives the lines between:

```python
# eess-exclude db/one-driver: the importer still reads the old file
import sqlite3
```

At the end of a line of code it waives the line below, not its own. A waiver with no reason turns
nothing green: the rule fails on the waiver itself ("This exclusion states no reason"), and nothing
waives that. The run lists each finding a comment waived.

In any other file, such as `.feature`, `.yml` or `.mmd`, no directive is read, so a finding there
cannot be waived and stays red. An `eess-exclude`
written in such a file is ignored without a message today; that gap is [bug 0421](../work/bugs/0421-a-waiver-in-a-file-the-kernel-cannot-lex-is-ignored-in-silence.md).

**A directive that cannot apply says so.** Two ways one goes inert, both of them
previously silent ([bug 0255](../work/bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md)):

- **No rule id on the chain.** A comment matches by rule id, so a chain without
  `.rule({ id })` has nothing to match. eess prints the file and the directive
  lines it found there, once per file. It deliberately does **not** suggest an
  id: from inside one rule's run there is no way to know whether a directive's id
  already belongs to another, working rule, and prescribing it would collide the
  two. Give the rule whatever id you meant.

  The message names the rule by its own sentence — `This rule ("that extend Base
should not import Legacy") declares no id …` — so several id-less chains over one
  file stay distinguishable with nothing for you to add. If a builder has no
  sentence to give, a `.because()` reason is used instead; `.because()` works
  without `.rule({ id })`.

- **Out of reach.** A single-line directive covers only the _next_ line, so a
  directive that is not immediately above the finding covers nothing. eess prints
  which directive suppressed nothing and points at `eess-exclude-start`/`-end`
  for a region. (What "the next line" means in a format where one physical line
  holds several logical ones — a markdown table row, say — is the dialect's
  business, not this page's: see [Markdown](./markdown.md).)

Both are stderr diagnostics, not findings: the violation the directive failed to
cover is already firing, so the build is red and the author is looking at it —
the diagnostic explains why their waiver did nothing. Directives are only read in
files that already produced a violation, so a sanction sitting in a clean file is
not reported today.

**Take a waiver out with the fix.** Not reported is not free. A waiver left over a line that has no
finding any more is told to nobody, in any dialect, and it waives the next finding of that rule on
that line: a defect,
[bug 0836](../work/bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)
([spike 1092](../work/spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md)
measured it and brings a design). Until it is mended, the way to catch one is the run's own list,
"N findings suppressed by inline … eess-exclude comments", which names each finding a comment waived:
a line there that nobody decided to waive is a stale comment that took something new.

### Exclusions vs Baseline

| Mechanism       | Purpose                               | Where defined               |
| --------------- | ------------------------------------- | --------------------------- |
| `.excluding()`  | Permanent intentional exceptions      | Test file (rule definition) |
| Inline comments | Permanent exceptions at code level    | Source file                 |
| Baseline        | Temporary violations to fix over time | `arch-baseline.json`        |

## Output Formats

### Terminal (Default)

Colored output with code frames, used when running locally:

```typescript
// Automatically detected
classes(p).should().notContain(call('eval')).check()
```

### GitHub Actions Annotations

When running in GitHub Actions, violations appear as inline annotations on PR diffs:

```typescript
import { detectFormat } from '@nielspeter/eess-ts'

const format = detectFormat() // 'github' in CI, 'terminal' locally

classes(p).should().notContain(call('eval')).check({ format })
```

### JSON

Machine-readable output for custom integrations:

```typescript
classes(p).should().notContain(call('eval')).check({ format: 'json' })
```

### Programmatic Format Detection

```typescript
import { detectFormat, isCI } from '@nielspeter/eess-ts'

const format = detectFormat() // auto-detects environment
const ci = isCI() // true in any CI environment
```

## Error Structure

When `.check()` throws, it throws an `ArchRuleError`:

```typescript
import { ArchRuleError } from '@nielspeter/eess-ts'

try {
  classes(p).that().extend('BaseRepository').should().notContain(call('parseInt')).check()
} catch (error) {
  if (error instanceof ArchRuleError) {
    console.log(error.violations) // ArchViolation[]
    console.log(error.message) // Formatted violation report
  }
}
```

### `ArchViolation` Shape

Each violation contains:

| Property     | Type                  | Description                                                  |
| ------------ | --------------------- | ------------------------------------------------------------ |
| `rule`       | `string`              | Human-readable rule description from the fluent chain        |
| `ruleId`     | `string \| undefined` | Unique rule identifier from `.rule({ id })`                  |
| `element`    | `string`              | Element identifier, e.g. `"OrderService"` or `"parseConfig"` |
| `file`       | `string`              | Absolute path to the source file                             |
| `line`       | `number`              | Line number where the violating element starts               |
| `message`    | `string`              | Human-readable description of what went wrong                |
| `because`    | `string \| undefined` | Rationale provided via `.because()`                          |
| `suggestion` | `string \| undefined` | Actionable suggestion for fixing the violation               |
| `docs`       | `string \| undefined` | Link to documentation (ADR, wiki, style guide)               |
| `codeFrame`  | `string \| undefined` | Source code snippet around the violation line                |

## Programmatic Access

For custom reporting, catch the error and process violations:

```typescript
import {
  ArchRuleError,
  formatViolations,
  formatViolationsPlain,
  formatViolationsJson,
} from '@nielspeter/eess-ts'

try {
  classes(p).that().extend('BaseRepository').should().notContain(call('parseInt')).check()
} catch (error) {
  if (error instanceof ArchRuleError) {
    // Re-format violations
    const plain = formatViolationsPlain(error.violations)
    const json = formatViolationsJson(error.violations)

    // Send to external system
    await reportToSlack(plain)

    // Or just count them
    console.log(`Found ${error.violations.length} violations`)
  }
}
```

## Code Frame Customization

The `generateCodeFrame()` utility can be used directly for custom formatting:

```typescript
import { generateCodeFrame } from '@nielspeter/eess-ts'

const frame = generateCodeFrame(sourceText, lineNumber, {
  // options
})
```
