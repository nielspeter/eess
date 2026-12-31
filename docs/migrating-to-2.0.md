# Migrating to 2.0

> Written for the release tagged `v2.0.0`, for npm and PyPI. If you come from 0.x, read
> [Migrating to 1.0](./migrating-to-1.0.md) first.

**What excuses a finding must excuse one.** Until 2.0 you could leave an excuse behind when the finding it was
written for was gone. The run stayed green, and the excuse took the next violation it matched. Both breaks of this
release are about that:

- **[A waiver comment that waives nothing](./violation-reporting.md#inline-exclusion-comments) is an error** of the
  rule it names: `// eess-exclude <rule id>: <why>`, in Python `# eess-exclude …`, in Markdown `<!-- eess-exclude … -->`.
- **[An entry of `.excluding()` that matches no finding](./violation-reporting.md#an-exclusion-that-excludes-nothing)
  is an error** of its rule, and `silent()`, which declares that an entry may match nothing, needs a reason.

So **a check that was green can turn red, though you changed nothing.** Most often there is nothing to mend in your
code: you delete a line that was already dead.

| npm                              | PyPI                 | from  | to    |
| -------------------------------- | -------------------- | ----- | ----- |
| `@nielspeter/eess`               | `eess`               | 1.4.0 | 2.0.0 |
| `@nielspeter/eess-ts`            |                      | 1.5.0 | 2.0.0 |
|                                  | `eess-py`            | 1.2.0 | 2.0.0 |
| `@nielspeter/eess-md`            | `eess-md`            | 1.1.2 | 2.0.0 |
| `@nielspeter/eess-mermaid`       | `eess-mermaid`       | 1.1.3 | 2.0.0 |
| `@nielspeter/eess-gherkin`       | `eess-gherkin`       | 1.1.2 | 2.0.0 |
| `@nielspeter/eess-crossvalidate` | `eess-crossvalidate` | 1.1.4 | 2.0.0 |

## What to do, in this order

1. **Upgrade every eess package together,** all of them in one command. `eess-crossvalidate` 1.x accepts any later dialect, so
   npm puts it beside 2.0 without a complaint. Your project then holds two kernels, and what a waiver waived in one is not
   known in the other. Afterwards `npm ls @nielspeter/eess` names 2.0.0 and no other version, and `pip check` finds nothing broken.
2. **Run your checks before you write a single reason,** in every package and under every Python version you run them
   for. A type checker now reports each `silent('x')`. That stops no rule: an entry without a reason is judged as any other.
3. **Delete what is red in every run,** the comments and the entries. Look at each rule first: if it examined fewer
   subjects than you expect, [the entry is right and the rule is not](#the-entry-is-right-and-the-rule-looks-at-too-little).
   Where packages share a list and each is checked apart, count: an entry told for every one of them is dead, and one told for some is not.
4. **Take `silent()` off the entries that are never red.** They are in use in every run, and a plain entry says so.
5. **Give a reason to what is left:** the entries that are red in some runs and in use in others.
   [Several packages with one list](#one-list-for-several-packages) says when you need not.

The order matters. An entry with a reason is told to nobody again, true or not, so whoever begins with step 5 keeps
every dead one. In one project with 40 entries in `silent()`, 18 were dead, 17 were in use in every run, 3 became
plain entries of the packages that have the file, and 2 got a reason.

## What the errors look like

A page asks the service, and never the database. `report` was mended long ago, `orders` too, and `admin` still reads
the database, which is accepted. Three excuses are left, and one of them is needed.

```ts
// arch.rules.ts
import { modules, project, silent } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')

export default [
  modules(p)
    .that()
    .resideInFolder('src/web/**')
    .should()
    .notImportFrom('src/db/**')
    .excluding(/\/web\/report\.ts$/, silent(/\/web\/admin\.ts$/))
    .expectAllExcluded()
    .rule({ id: 'web/no-database', because: 'a page asks the service' }),
]
```

`src/web/orders.ts` begins with this line, above its import of the service:

```ts
// eess-exclude web/no-database: the service is not written yet
```

`npx eess-ts check arch.rules.ts` was green in 1.x. In 2.0 it says this, each line shortened here where it ends in `…`:

```text
  This exclusion excludes nothing: /\/web\/report\.ts$/ matches no finding of 'web/no-database'. Either the rule does …
  arch.rules.ts:1 — /\/web\/report\.ts$/

  This waiver waives nothing: 'web/no-database' has no finding left on the line under it. Either the finding it was …
  src/web/orders.ts:1 — web/no-database@…

✗ eess-ts — 1 rule across 1 file · 1 of 1 rule failing · 2 violations (64ms)
  `web/no-database` looked at 3 of 5 modules
```

And `tsc`, where it reads the rule file too, says of `silent()` without a reason:

```text
arch.rules.ts(12,38): error TS2554: Expected 2 arguments, but got 1.
```

The same in Python:

```python
# arch_rules.py
from eess_py import files, modules, pattern, project, silent

p = project()

RULES = [
    modules(p)
    .that()
    .reside_in("shop/web/**")
    .should()
    .not_import(files("shop/db/**"))
    .excluding(pattern(r"/web/report\.py$"), silent(pattern(r"/web/admin\.py$")))
    .expect_all_excluded()
    .rule(id="web/no-database", because="a page asks the service"),
]
```

```python
# eess-exclude web/no-database: the service is not written yet
```

`eess check arch_rules.py`, and `mypy arch_rules.py`:

```text
  This exclusion excludes nothing: pattern(r"/web/report\.py$") matches no finding of 'web/no-database'. Either the …
  arch_rules.py:1 — pattern(r"/web/report\.py$")

  This waiver waives nothing: 'web/no-database' has no finding left on the line under it. Either the finding it was …
  shop/web/orders.py:1 — web/no-database@…

✗ eess — 1 rule across 1 file · 1 of 1 rule failing · 2 violations (71ms)
  `web/no-database` looked at 3 of the 6 Python files read
```

```text
arch_rules.py:12: error: Too few arguments for "silent"  [call-arg]
```

**The way out.** Delete the comment, and the entry for `report`. The run says nothing of `admin`, so that entry is in use, and
`silent()` comes off:

```ts
    .excluding(/\/web\/admin\.ts$/)
```

```python
    .excluding(pattern(r"/web/admin\.py$"))
```

Both runs are green again, and no line of code has changed. Each error ends in a `Fix:` line that names these ways out and the others. The
guide has them all, [for an entry](./violation-reporting.md#an-exclusion-that-excludes-nothing) and
[for a comment](./violation-reporting.md#inline-exclusion-comments). The ones you are most likely to meet:

- **You kept the entry to say that a folder is gone.** Say it on the rule that forbids the folder:
  [`.expectMissing('src/legacy/**')`](./modules.md#a-folder-that-is-not-there-yet-or-no-longer), in Python
  [`.expect_missing("shop/legacy/**")`](./python.md#a-folder-that-is-not-there-yet-or-no-longer). It fails the day the folder is there, and
  the last 1.x release, `v1.4.0`, has it.
- **The entry never matched.** A text is compared whole, and a file is an absolute path, so `'src/web/admin.ts'` matches
  nothing. Write the end of the path as a pattern, as above.
- **A comment and an entry excuse one finding.** The entry takes it first. Keep one of the two.
- **Two rules share one id and are checked apart,** by two `.check()` calls, say. Each takes the other's excuse for a dead one. Check
  them in one run, or give each an id of its own.

Nothing else removes these errors: not `.warn()`, not a baseline, not a diff-aware run. A rule that could not judge says nothing
of its excuses, so mend that finding first and run again.

## The entry is right, and the rule looks at too little

`admin.ts` moved to `src/web/admin/page.ts`, and this rule selects one level of folders:

```ts
modules(p)
  .that()
  .resideInFile('src/web/*.ts')
  .should()
  .notImportFrom('src/db/**')
  .excluding(/\/web\/admin\//)
```

```python
modules(p).that().reside_in("shop/web/*.py").should().not_import(files("shop/db/**")).excluding(pattern(r"/web/admin/"))
```

The page still reads the database, but the rule does not see it any more. The error names the entry, and the number in
it is what to read. There are three pages, and in both languages it says:

```text
Either the rule does not look at what it was written for any more: it examined 2 subjects; or the finding is gone; …
```

**Keep the entry, and mend the selection:** `'src/web/**'`, `"shop/web/**"`. Then the rule looks at three, the entry is in
use, and the run is green. Without the entry the run would be green too, over a rule that looks past what it was written for.

Two more errors can follow, and both are right:

- **The entry is still told.** What it names may have a new name too: a method is `Client.getAll` in a finding, and the entry says
  `getAll`. Write the entry as the finding names it now.
- **"… suppressed every one of them".** The rule finds only what is accepted. If that is what you mean, end it in `.expectAllExcluded()`,
  in Python `.expect_all_excluded()`.

## One list for several packages

Only `api` has a worker, and each package runs the same rule file in its own folder:

```ts
// each.rules.ts
import { modules, project } from '@nielspeter/eess-ts'

export default [
  modules(project('tsconfig.json'))
    .should()
    .notImportFrom('node:sqlite')
    .excluding(/\/worker\.ts$/)
    .expectAllExcluded()
    .rule({ id: 'no-sqlite', because: 'only the worker keeps a file of its own' }),
]
```

`npx eess-ts check ../each.rules.ts` is green in `api`, and red in `web`:

```text
  This exclusion excludes nothing: /\/worker\.ts$/ matches no finding of 'no-sqlite'. Either the rule does not look …
```

**Check them in one run, if you can.** An entry that one rule uses is in use for every rule of the same id in that run, so no `silent()`
is needed, and the entry is told the day no package needs it. Run at the root, this is green:

```ts
// all.rules.ts
import { modules, project } from '@nielspeter/eess-ts'

export default ['api', 'web'].map((name) =>
  modules(project(`${name}/tsconfig.json`))
    .should()
    .notImportFrom('node:sqlite')
    .excluding(/\/worker\.ts$/)
    .expectAllExcluded()
    .rule({ id: 'no-sqlite', because: 'only the worker keeps a file of its own' }),
)
```

```python
# all_rules.py
from eess_py import modules, modules_named, pattern, project

RULES = [
    modules(project(name))
    .should()
    .not_import(modules_named("sqlite3"))
    .excluding(pattern(r"/worker\.py$"))
    .expect_all_excluded()
    .rule(id="no-sqlite", because="only the worker keeps a file of its own")
    for name in ("api", "web")
]
```

**Where each package has a run of its own,** declare the entry, with the reason. That is green in both:

```ts
    .excluding(silent(/\/worker\.ts$/, 'only the api has a worker'))
```

```python
    .excluding(silent(pattern(r"/worker\.py$"), "only the api has a worker"))
```

No run can tell you that such an entry matches nothing anywhere, so read those when you read the list.

## What the upgrade does not find

An excuse left over that already covers a new violation excuses something, so it is in use and the run stays green, as before. For the
comments, read once the run's own list, "N findings suppressed by inline … eess-exclude comments". Nothing lists what
`.excluding()` took: an entry whose reason nobody knows may be one.

## What did not change

- **No public name is gone.** We compared everything that the packages of `v1.4.0` export, on npm and on PyPI, with 2.0: each entry point,
  each name, each step of each builder with its arguments. `silent()` is the one that asks for more. New are `LookedAt`, `silent` and
  `SilentExclusion` from the packages that lacked them, and the steps of eess-py named below.
- **No default is another one,** and `.expectAllExcluded()` is as it was.
- **A baseline that 1.x wrote is read as it is,** and 2.0 writes the same entries.

## What else is in 2.0

**These too can turn a green run red.** Each finding was there before, and the rule did not see it. All are about the globs or
lists of eess-ts. The finding names the import or the file that was passed over, or says what to write:

- **A `!` that takes nothing out,** as in `onlyImportFrom('**', '!**/*.test.ts')` or `dependOn('src/log/**', '!src/log/old/**')`, and a
  `!` before a folder without its stars, `'!src/old'`, let everything through. They are [told now](./core-concepts.md#how-a-path-glob-is-matched).
- **Braces are [the globs they make](./core-concepts.md#several-globs-in-braces):** `'{src/infra/**,src/old/**}'` finds what its halves find. It passed over some files and imports.
- **A package is found [by its folder](./modules.md#a-package-by-its-folder):** `notImportFrom('**/node_modules/express/**')` finds `import 'express'` with or without types.
  A ban is best written by the name, `'express/**'`.
- **`haveFields()` and `acceptArgs()` given an empty list** are told. They passed whatever the schema said.

**New, and worth a look:**

- **Each run ends with [how much each rule looked at](./cli.md#how-much-each-rule-looked-at),** in all dialects. That is where you see
  the rule of the section above before its entry tells you.
- **eess-py: [`classes(p).that().extend("app.db.Model")`](./python.md#what-a-class-extends)** selects the classes under a base, whatever name a file gives it.
- **eess-py: [`have_type_hints(enumerations=[…])`](./python.md#typed-fields)** names the enumerations of a package that is not installed where the rules run.
- **The run right after an edit** costs what any run costs: 0.4 s where it was 2.3 s, over 200 Python modules.
