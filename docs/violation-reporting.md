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

An exclusion that matches nothing [is an error](#an-exclusion-that-excludes-nothing), so a list of exceptions names only what the rule finds today.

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
  .excluding(/\/src\/legacy-bridge\.ts$/)
  .expectAllExcluded()
  .check()
```

A rule whose exclusions leave a finding is not affected, and one that finds nothing fails for each exclusion instead. So a
rule that declares `.expectAllExcluded()` and passes has an exact list: every violation it finds is excused, and every entry
excuses one.

#### An exclusion that excludes nothing

**An entry of `.excluding()` that matches no violation of its rule fails the rule** ([ADR-028](../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)).
It says "this violation is accepted", and there is none; left in the list, it would excuse the next violation it matches.
The finding names the rule and the entry as you wrote it, and `eess-ts check` names the rule file:

```text
This exclusion excludes nothing: 'legacy-bridge.ts' matches no finding of 'app/no-legacy'.
```

It comes about in one of five ways:

- **What the entry is for is still in the code, and the rule does not look at it any more.** See this first: the finding says
  how many subjects the rule examined, and a number that is too low means that what it selects (its `.that()`, or the folders,
  slices or sides it was given) has stopped to match, after a move, say. Mend the selection and keep the entry, which is what
  showed it.
- **The violation it was written for is gone**, mended or with the code it was in. Take the entry out. A rule that ends in
  `.notExist()` then examines 0 subjects, which is what it asks for. If you kept the entry to say that a folder is not there,
  not yet or no longer, say it on the rule that forbids the folder: [`.expectMissing()`](/modules#a-folder-that-is-not-there-yet-or-no-longer)
  fails the day the folder is there, and `silent()` does not.
- **It is not written as the violation names itself.** A string must be the whole of the violation's element, its file or its
  message, and a violation's file is an absolute path. So `'src/legacy-bridge.ts'` matches nothing. Write the end of the
  path as a pattern: `/\/src\/legacy-bridge\.ts$/`.
- **The rule says that it looks at nothing**, by `.expectEmpty()`, so it has no violation to accept. Take the entry out, and
  write one when the rule looks at something.
- **It is in use, but not in this run or not by this rule.** Do not delete it there:
  - _Several rules are given one list._ Give each rule the entries it uses. A preset of your own can take the list by rule id,
    as the presets of `eess-ts` take `overrides`.
  - _Two rules share one id._ Where eess sees both (`eess-ts check`, `eess check`, their `baseline`, `checkAll()`,
    `collectViolations()`, a preset), an entry that one of them uses is in use for the other. A rule checked on its own
    (`.check()`, `.warn()`, `.violations()`) is taken as the only one of its id, and says that the other's entries match
    nothing. Check the two together, or give each an id of its own.
  - _One rule runs over several projects_, or under two interpreters, and only some of them have the violation. Declare the
    entry with `silent()` and the reason:

```typescript
import { functions, newExpr, silent } from '@nielspeter/eess-ts'

functions(p)
  .should()
  .notContain(newExpr('URLSearchParams'))
  .excluding('Asset.getImageUrl', silent('Worker.sign', 'only the api workspace has a worker'))
  .check()
```

`silent()` needs the reason: a type checker asks for it, and a run judges an entry without one like any other. No run can tell you
that such an entry matches nothing _anywhere_, nor that its reason is no longer true, so read those when you read the list
([bug 1200](../work/bugs/1200-a-silent-entry-is-quiet-for-ever-whatever-its-reason-says.md)). Before you write a reason, run the
rule with the entry as a plain one: if it fails in every project, delete the entry.

Nothing else removes the finding: not `.warn()`, not another exclusion, not a waiver comment, not a baseline, not a
diff-aware run. `eess-ts baseline` lists each one with what to do. Two entries that match the same violation are both in use,
and so is an entry over a violation that a comment or a baseline would take, for an exclusion is asked first. A rule that could
not judge (a selector that matches nothing, say) says nothing of its list: mend that first.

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
Requires a reason -- a comment with no reason, over a finding, waives nothing for the build: the rule
it names fails on the comment itself ("This exclusion states no reason"), in every dialect, and nothing
waives that.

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

**A waiver that waives nothing is an error.** A waiver says "this rule's finding here is accepted, for
this reason". Where the rule has no finding under the comment, it says something of the code that is not
so, and left there it would excuse the next violation written on that line. So it is a finding of the
rule it names, at the comment's file and line. A run (`eess-ts check`, `eess check`, `checkAll()`, a preset) says it
in every file of the rule's project, whether or not the rule selects that file; a rule checked on its own (`.check()`,
`.warn()`, `rules_test()`) says it in the files where it examined something ([ADR-028](../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)). The finding names the ways it comes about:

- the finding it was written for is gone: **take the waiver out with the fix**;
- the comment is no longer on the line above it. A single-line directive covers only the _next_ line:
  move it there, or put `eess-exclude-start`/`-end` around a region. (What "the next line" means in a
  format where one physical line holds several logical ones, a markdown table row, say, is the
  dialect's business: see [Markdown](./markdown.md));
- the rule does not judge this file: a document moved to a frozen folder with its waiver, say, where the
  rule reads live documents. Take the comment out as you close the document;
- the rule has an `.excluding()` that takes the finding first: keep one of the two.

Removing the comment clears it, and nothing else does: not `.warn()`, not `.excluding()`, not another
waiver, not a baseline, not a diff-aware run. `eess-ts baseline` lists each one, with its line. A comment
that names several rules loses the one id, and is kept for the others.

**When the comment is in use, and only this run does not know it,** do not delete it:

- **Two rules that share one id.** Where eess sees both (`eess-ts check`, `eess check`, their
  `baseline`, `checkAll()`, `collectViolations()`, a preset), a waiver that one of them uses is in use
  for the other. A rule checked on its own is taken as the only one of its id in the files it examines: of a
  file that both examine it says that the other's waiver waives nothing. Check the two together, or give each an
  id of its own, or write an entry in the `.excluding()` of the rule that has the violation, in place of the comment
  (with `.expectAllExcluded()` where that is every violation the rule has).
  Rules of one id for one folder each, one per package, need none of this: each speaks of its own folder.
- **Two `tsconfig.json`s that both take the file in,** with a rule of one id for each: the same, and the
  same ways out; or let one of the two take the file in.
- **One rule under two interpreters,** in a test matrix: a module that Python 3.12 has and a package
  supplies on 3.13 is a finding under one of them only. Run the rules in one job of the matrix.

**Which files are the rule's project:**

- For eess-ts, the files its `tsconfig.json` takes in with `files` and `include`, wherever they lie; for
  eess-py, the Python files under the project's root that `project()` does not leave out; for eess-md,
  every document of the corpus, frozen ones too. eess-gherkin and eess-mermaid have none: no directive is
  read in a `.feature` or `.mmd` file.
- A file that only an import brought in is not searched, and neither is a dependency's under
  `node_modules`: a waiver there is for the project that takes the file in to answer for. So under a
  `tsconfig.json` whose `files` names an entry alone, no other file is searched: use `include`.

**What is not said:**

- **A comment in a file where no rule examined anything, if you only ever check rules on their own.** The selection has moved away
  from the file, or what the rule looked for was the subject itself (`.should().notExist()`) and is gone. The comment hides nothing
  today, and would excuse the next violation there. One run over all your rules in CI says it: `eess-ts check`, `eess check`, or
  `checkAll()` in a test.
- **A violation that a comment left over hides already.** The comment waives something then. Find those
  by reading the run's own list once, "N findings suppressed by inline … eess-exclude comments", which
  names each finding a comment waived: a line there that nobody decided to waive is a comment left over
  that took something new.
- **A rule that could not judge** (a selector that matches nothing, a condition that threw) says nothing
  of its waivers, and neither does another rule of its id in that run. Mend that finding first; what is
  left over is said then.
- A waiver of an id no rule of the run holds, mistyped or removed ([bug 0836](../work/bugs/0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)).
- One in a file where the rule has no finding, where the rule is a builder of your own that extends
  `TerminalBuilder`, or a binding of two dialects, for it hands eess its findings and no files
  ([bug 1105](../work/bugs/1105-a-rule-whose-builder-names-no-files-is-not-told-of-a-waiver-that-waives-nothing.md)).

**A rule with no id says that no waiver can apply to it.** A comment matches by rule id, so a chain
without `.rule({ id })` has nothing to match. eess prints the file and the directive lines it found
there on stderr, once per file, where the rule has a finding ([bug 0255](../work/bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md)). It deliberately does **not**
suggest an id: from inside one rule's run there is no way to know whether a directive's id already
belongs to another, working rule, and prescribing it would collide the two. Give the rule whatever id
you meant. The message names the rule by its own sentence — `This rule ("that extend Base should not
import Legacy") declares no id …` — so several id-less chains over one file stay distinguishable with
nothing for you to add. If a builder has no sentence to give, a `.because()` reason is used instead;
`.because()` works without `.rule({ id })`.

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
