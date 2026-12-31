# @nielspeter/eess

## 2.0.0

### Major Changes

- 9f47de8: **Breaking (@nielspeter/eess):** a waiver comment that waives nothing is now an error of the rule it names, so **a check that was green can turn red, though you changed nothing.** `// eess-exclude <rule id>: <why>` (in Python `# eess-exclude …`, in Markdown `<!-- eess-exclude … -->`, between two JSX tags `{/* eess-exclude … */}`, or a block from `eess-exclude-start` to `eess-exclude-end`) excuses a finding of that rule. Where the rule has no finding there, the comment excuses the next violation written under it. In 1.x that was told to nobody, or by a line on stderr.

  **Upgrade the eess packages together, and delete the comment, unless another run needs it.** [Migrating to 2.0](https://github.com/nielspeter/eess/blob/main/docs/migrating-to-2.0.md) says in which order to go and shows what a run says. [The guide](https://github.com/nielspeter/eess/blob/main/docs/violation-reporting.md#inline-exclusion-comments) has each way it comes about with its way out, when a comment is in use and only this run does not know it, and which files are searched.

  Beside it:
  - The line `Exclusion comment for '<id>' at <file>:<line> suppressed nothing` on stderr is gone; the error is said in its place.
  - A waiver with no reason that waives nothing is this one error. It was said as "This exclusion states no reason … it is silently suppressing a real finding", which was not true of it. A waiver with no reason over a finding is the error it was.
  - eess-md's `adrEnforcement` (Python: `adr_enforcement`) now tells the run what its waiver comments removed: those findings are counted in the run's "N findings suppressed" and in the JSON report's `commentSuppressed`, as every other rule's are.

- f84fd3f: **Breaking (@nielspeter/eess):** an entry of `.excluding()` that matches no finding of its rule is now an error of that rule, and `silent()` takes a reason. So **a check that was green can turn red, though you changed nothing.** An entry says that a finding is accepted. Where there is none, it excuses the next finding it matches. In 1.x that was a line on stderr, `Unused exclusion '…'`, and the run passed.

  **Run 2.0 before you write a single reason.** An entry with a reason is told to nobody again, true or not, so whoever begins with the reasons keeps every dead entry. [Migrating to 2.0](https://github.com/nielspeter/eess/blob/main/docs/migrating-to-2.0.md) says in which order to go, and shows what a run says, how to see that the entry is right and the rule looks at too little, and what to do with one list for several packages. [The guide](https://github.com/nielspeter/eess/blob/main/docs/violation-reporting.md#an-exclusion-that-excludes-nothing) has each way it comes about, with its way out.

  **`silent(pattern, reason)`.** The reason is required. `silent('x')` no longer type-checks, in TypeScript or in Python; it still runs, declares nothing, and the entry is judged like any other.

  Beside it:
  - An entry that matches a finding another entry of the list takes first is in use. It was called unused.
  - An exclusion of a finding that nothing may suppress is no longer called stale.
  - eess-md reads `silent()`, which it refused. On Node, `silent` is now exported by each package whose rules take `.excluding()`; `@nielspeter/eess-md`, `@nielspeter/eess-gherkin` and the entries of `@nielspeter/eess-crossvalidate` that export `correspondence` did not.
  - `.expectAllExcluded()` is as it was. With this, a rule that declares it and passes has an exact list: every finding is excused, and every entry excuses one.

### Minor Changes

- 602c9bd: **A check that was green can turn red**: any import met `dependOn('!src/log')`, one of a file in `src/log` too, and the rule said nothing (bug 1282). An import leads to a file, and no file has the path of a folder. A selection by `.that().notImportFrom('!src/log')` left out each module that imports anything for the same reason. Both fail now, as `onlyImportFrom('!src/log')` does:

  ```
  A glob of this rule's import condition names a folder, and an import leads to a file: "!src/log" matches the folder
  "src/log", which exists, and no file, so any import meets it. To name what is in it, write "!src/log/**".
  ```

  A scope alone, `'!@acme'`, is told in the same way. No baseline or comment takes the finding away. Write the glob that it gives. What the rule finds then was there before, and the rule did not see it.

- 64d1556: **A check that was green can turn red**: `onlyBeImportedVia('!src/old')` let every importer in, those in `src/old` too, and said nothing (bug 1224). The globs are asked of the path of each file that imports, and no file has the path of a folder. Such a rule now fails, as `notImportFrom('src/old')` does:

  ```
  A glob of this rule's importer condition names a folder, and an importer is a file: "!src/old" matches the folder
  "src/old", which exists, and no file, so it lets every importer in. To name what is in it, write "!src/old/**".
  ```

  It is told of `'!src/old/'`, `'!old'` and `'!**/old'` too, where the folder exists, and beside any other glob. No baseline or comment takes the finding away. Write the glob that it gives. If the rule then finds importers, they were there before, and the rule did not see them.

- 6598711: **A check that was green can turn red**: any import met `dependOn('src/log/**', '!src/log/old/**')`, one of the old log or of `zod` too, and the rule said nothing (bug 1223). One glob that matches is enough, and a `'!…'` matches all that it does not name. A selection reads its globs in the same way: `.that().notImportFrom('src/infra/**', '!src/infra/pub.ts')` left out each module that imports anything, so its rule judged next to none. Both are told now, as `onlyImportFrom('src/**', '!src/infra/**')` is:

  ```
  A glob of this rule's dependOn() takes nothing out: an import meets it where any one of its globs matches.
  Each import that "!src/log/old/**" names is matched by "src/log/**", and it matches every other, so every
  import meets it, and it finds only a module that imports nothing. Write two steps:
  .satisfy(dependOn("src/log/**")).andShould().notImportFrom("src/log/old/**"). They also find a module that
  imports both: something that counts, and something that a "!" names.
  ```

  For the selection it says to write `.satisfy(or(predicateNotImportFrom("src/infra/**"), importFrom("src/infra/pub.ts")))`, which also selects a module that imports both.

  The finding stands in the place of what the rule found, a module that imports nothing among it: that is found again by the steps to write. No baseline or comment takes the finding away. What the rule finds then was there before, and the rule did not see it. A `'!…'` alone is as it was, and so is one with exceptions to it, `dependOn('!src/log/**', 'src/log/index.ts')`. What a glob matches is as it was too.

- 811cb60: **Each run says some lines more**: how much each rule looked at. A rule whose glob had come to match 2 files, where it matched 200, passed in the same words as one that looked at all of them (bug 0174). `eess-ts check` and `eess check` write now, after the summary:

  ```
  ✓ eess-ts — 3 rules across 1 file · 0 failing (0.4s)
    what each rule looked at:
      1 of 214 modules: `api/no-express`
      38 of 214 modules: `domain/no-infra`
      all 1290 functions: `no-eval`
  ```

  It is no finding and no exit code changes: a rule about one file looks at one, and that is right. A run of more than eight rules names eight at most, those that looked at the smallest part. Where every rule looked at everything it is one line, `every rule looked at everything: all 214 modules`, and the number is worth reading: a `tsconfig.json` that has come to load 3 files gives a green run too. A rule that does not say it, one of eess-md or of a builder class that you wrote, is counted: `(1 other rule does not say)`. With hundreds of rules the lines cannot tell you which one shrank. The guide says how to compare the JSON of two runs for that.

  In `--format json`, `rules` has an entry for each rule, with `rule`, `ruleId`, `examined`, `unit`, and `of` where there is a whole. It stands after `violations` now, and it is there in each run of eess-ts, where it was there only for a rule with `.expectMissing()`. The keys that were there are as they were. In `--format github` the lines are in the log, and no annotation.

  What `.violations()` answers has `looked`, the same entries, in a merged receipt one for each of its rules; the type is `LookedAt`.

  For eess-py: it said the one rule that looked at least, and says the lines above now. Each entry of `rules` has `unit` as well.

  Under a test runner nothing more is printed. You have to update eess-ts for the lines: an eess-ts that you do not update writes what it wrote.

- 05f114b: **A check that was green can turn red**: `haveFields()` and `acceptArgs()` of a GraphQL `schema()` rule passed where they were given an empty list, whatever the schema is (bug 1272). Nobody writes that by hand; a list that is spread into the call, and has become empty, does. It is a finding of the rule now, as it is for `notImportFrom()` and `notDependOn()`:

  ```
  acceptArgs() names no argument, so it asks nothing and can never fail. Name the arguments that it is about.
  Where the list is rightly empty, leave this condition out while it is, and the whole rule if it has no other.
  ```

  It is told also where the rule has other conditions, beside what those find, and `eess-ts doctor` tells it where it has none. No baseline, no comment and no `.excluding()` takes it away. A rule with `.expectEmpty()` is as it was.

- 614dd17: **A check that was green can turn red**: `onlyImportFrom('**', '!**/*.test.ts')` passed over every import there is, and said nothing (bug 1227). The `'**'` allows what the `'!…'` was to take out, for an import is allowed where any one of the globs allows it. eess-ts said so already of a `'!…'` made of whole names, `'**', '!src/infra/**'`. It says so now where a `*` stands beside letters too, `'!**/*.test.ts'`, `'!src/infra/d*'`, `'!node:*'`, in `onlyImportFrom()`, `onlyImportFromWithOptions()`, `onlyDependOn()` and `onlyBeImportedVia()`, and in the `shared` of `layeredArchitecture()` and `strictBoundaries()`:

  ```
  A glob of this rule's import condition takes nothing out: an import is allowed where any one of the step's
  globs allows it. Each import that "!**/*.test.ts" names is allowed by "**", and it allows every other,
  so the step can find none. Write two steps: .onlyImportFrom("**").andShould().notImportFrom("**/*.test.ts").
  ```

  No baseline or comment takes the finding away. Write the steps that it gives. If the rule then finds imports, they were there before, and the rule did not see them. What a glob matches is as it was, and a rule that finds an import is not told this.

- 96226fa: **The rules of eess-md, eess-gherkin, eess-mermaid and eess-crossvalidate say how much they looked at too**, in the lines that a run ends with and in `rules` of `--format json`. A rule over documents whose folder had been renamed, so that it found one document of 164, passed in the same words as before:

  ```
  ✓ eess-ts — 3 rules across 1 file · 0 failing (0.4s)
    what each rule looked at:
      1 of 164 documents: `plans/have-a-state`
      3 of 214 rows: `plans/board-is-linked`
      ADR index row (28) and ADR file (28): `spec/adr-index`
  ```

  - **A rule that compares two sides says how many each holds**, by the label that you gave it: `correspondence()`, `crossProject()`, `adrCitationsResolve()` and `diagramMatchesCode()`. Look at it where a rule asks one direction: that the other side has fallen to one is no finding, and here it shows. In the JSON the entry has `sides`, `[{ "label", "count" }, …]`, beside `examined`.
  - **`rows()` says of how many rows there are in all tables**, for a table that has lost its heading is not in what the rule names.
  - `adrEnforcement()` and `honestyAtClose()` have an entry for each of their rules, by the id that its findings have.
  - **`eess-mermaid check` ends with the lines as well.** Its `--format json` writes a document for each rule that fails, and that has the rule's own entry.
  - `(1 other rule does not say)` is now a rule of a builder class that you wrote.

  No finding and no exit code changes. Update the eess packages together for it.

- dc57d9b: **The run right after an edit costs what any run costs** (bug 1085). A file's time is not trusted until it is two seconds old, so until then each rule read the whole project again. Now eess compares what the changed files hold with what it read, and reads the project once.

  | right after one file changed        | before | now   | at rest |
  | ----------------------------------- | ------ | ----- | ------- |
  | eess-py, 14 rules over 200 modules  | 2.3 s  | 0.4 s | 0.4 s   |
  | eess-py, 2 rules over 3,000 modules | 5.6 s  | 3.2 s | 3.1 s   |
  | eess-ts, 14 rules over 200 modules  | 0.6 s  | 0.2 s | 0.2 s   |

  That is the run a coding agent makes after each edit, and the one a CI job makes after a checkout. A second change to a file within its clock's grain is still seen, by what the file holds.

  No rule's answer changes, and there is nothing to do.

### Patch Changes

- 628b10b: `onlyBeImportedVia('src/**', '!src/old/*')` was told that it can find no importer over a project in which it finds one, a file whose name holds a line break (bug 1226). It says which file that is now. For any other name nothing changes.
- Updated dependencies [602c9bd]
- Updated dependencies [64d1556]
- Updated dependencies [6598711]
- Updated dependencies [2e28a45]
- Updated dependencies [811cb60]
- Updated dependencies [05f114b]
- Updated dependencies [614dd17]
- Updated dependencies [9f47de8]
- Updated dependencies [f84fd3f]
- Updated dependencies [628b10b]
- Updated dependencies [90de00a]
- Updated dependencies [9a5f9a5]
- Updated dependencies [96226fa]
- Updated dependencies [81113a0]
- Updated dependencies [1bfb1d3]
- Updated dependencies [4ac8372]
- Updated dependencies [dc57d9b]
- Updated dependencies [fc63bce]
  - @nielspeter/eess-binding@1.7.0

## 1.4.0

### Minor Changes

- a9fe802: **A check that was green can turn red**: a condition that forbids what a list names passed where the list was empty, whatever the code is (bug 1271). Nobody writes `notDependOn()` with no names by hand. A list that is spread into it does, once it has become empty:

  ```ts
  const old = readdirSync('src/features').filter((name) => name.startsWith('old-')) // [] since the last was renamed
  slices(p)
    .matching('src/features/*/')
    .should()
    .notDependOn(...old)
  ```

  It is a finding of the rule now:

  ```
  notDependOn() names no slice, so it asks nothing and can never fail. Name the slices that it is about. Where the
  list is rightly empty, leave this condition out while it is, and the whole rule if it has no other.
  ```

  **Who is affected:** you give an empty list to `notDependOn()` or `respectLayerOrder()` of a `slices()` rule, or to `notImportFrom()`, `notImportFromWithOptions()`, `onlyHaveTypeImportsFrom()`, `mustNotDependOn()` or `typeOnlyFrom()` of a `modules()` rule. It is told also where the rule has other conditions, beside what those find; `eess-ts doctor` tells it where it has none. No baseline, no comment and no `.excluding()` takes it away.

  **What to do:** look at why the list is empty; a folder it is read from may have moved. If it is rightly empty, one rule for each package say, of which one forbids nothing, leave the condition out while it is: `if (old.length > 0)`.

  A condition that allows a list is as it was: `onlyImportFrom()` with none allows nothing, and finds every import. So are a predicate, `.that().notImportFrom()`, the presets, and a rule with `.expectEmpty()`.

- fbafe04: **A finding can go quiet** (bug 1254): a class that extends one of a package now extends what stands above it too, where that comes from a second package that exports for `import` alone. `should().extend('Component')` reported such a class and does so no longer.

  **A check that was green can turn red**, for the same reason: `should().notExist()` over the classes that `extend()` or `implement()` finds, and over the types that `extendType()` finds. And under `node16` or `nodenext` with a `baseUrl`, `notImportFrom('src/shared')` is told that it can catch nothing, for an ES module cannot import a folder by its name. Write `'src/shared/**'`.

  eess asked for the imports that a package's own files write as those of a CommonJS file. It asks now as TypeScript does, by the `type` and the extension of that file.

  **Who is affected:** few. The projects are under `"module": "node16"` or `"nodenext"`, or have a package under `bundler` whose files are CommonJS. Of 9,931 imports in the ES modules of 3,029 installed packages, 21 led to no file, and none of these changes a rule that we know of.

- 42efbcc: **A test that was green can turn red**: a `crossLayer()` rule whose `mapping()` keeps no pair of files compares nothing, and `.check()`, `.warn()` and `.violations()` passed it (bug 1262). It fails now, and says what there was to compare:

  ```
  mapping() kept no pair of files, so this rule compared nothing and cannot fail. What it could have kept:
  12 between the layers "routes" and "schemas".
  ```

  **Who is affected:** you have a `crossLayer()` rule with `haveConsistentExports()`, `satisfyPairCondition()` or a condition of your own, you end it with `.check()`, `.warn()` or `.violations()`, and its `mapping()` returns `true` for nothing: a suffix that was renamed, say. That rule has checked nothing. Under `eess-ts check` and `checkAll()` it was red already, and reads better now: the text told you to write `.expectEmpty()`, which `crossLayer()` refuses.

  **What to do:** mend `mapping()`. If the files that are to pair are not there yet, or no longer, give their layer a glob of those files alone, and declare it with `.expectMissing('schemas')`. If `mapping()` keeps the pairs that must **not** be, and no pair was the good answer, keep every pair, `mapping(() => true)`, and let `satisfyPairCondition()` find them. No baseline, no comment and no `.excluding()` takes the finding away.

  A rule that keeps one pair or more is judged as before, and so is one with `haveMatchingCounterpart()`, which finds each file that has no pair.

  In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one. `.expectMissing()` is a step of this release's eess-ts, so there `mapping()` is what to mend.

- 96ae59a: **A check that was green can turn red**: `onlyImportFrom('src/**', '!src/infra/**')` passed over every import there is, and said nothing (bug 1260). An import is allowed where any one of the globs allows it. `'src/**'` allows what is in `src/infra`, so the `'!…'` takes nothing out, and it allows everything outside `src/infra` too. A rule that can find nothing for that reason fails now, and says what to write:

  ```
  A glob of this rule's import condition takes nothing out: an import is allowed where any one of the step's
  globs allows it. Each import that "!src/infra/**" names is allowed by "src/**", and it allows every other,
  so the step can find none. Write two steps: .onlyImportFrom("src/**").andShould().notImportFrom("src/infra/**").
  ```

  No baseline or comment takes the finding away, and while it stands the rule's other findings are not shown. Write the two steps, with your own globs in them. If the rule then finds imports, they were there before, and the rule did not see them. The second step forbids all of the folder. To keep an exception, write `.onlyImportFrom('!src/infra/**', 'src/infra/index.ts')` in its place.

  You are affected in `onlyImportFrom()`, `onlyImportFromWithOptions()` and `onlyDependOn()`, and in the `shared` of `layeredArchitecture()` and `strictBoundaries()`, where a glob that ends in `/**` stands above a `'!…'`: `'src/**', '!src/infra/**'`, or `'**', '!src/infra/**'`. Both have plain names, `*` or `**` between their slashes, and at most one `{a,b}`: of any other glob nothing is told.

  **What a glob matches is as it was, and a rule that can find an import is not told this.** `'!src/infra/**', 'src/infra/index.ts'` allows all but that folder, and its index, as it reads. These are as silent as before, and find fewer imports than they read as: `'!src/infra/**', '!src/old/**'`, `'src/shared/**', '!src/infra/**'`, `'src/app/**', '!**/*.test.ts'`. `'**', '!**/*.test.ts'` finds none, and is silent too: write `.notImportFrom('**/*.test.ts')`. Where you want two things of an import, write two steps.

  In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.

- 62d556d: **A check that was green can turn red**: `onlyBeImportedVia('src/**', '!src/old/**')` let the files of `src/old` import the module, and said nothing (bug 1222). An importer is allowed where any one of the globs matches it. `'src/**'` allows what is in `src/old`, so the `'!…'` beside it takes nothing out, and it allows every file outside `src/old` too. A rule that can find nothing for that reason fails now, and says what to write:

  ```
  A glob of this rule's importer condition takes nothing out: an importer is allowed where any one of the step's
  globs allows it. Each importer that "!src/old/**" names is allowed by "src/**", and it allows every other, so
  the step can find none. Write two steps: .onlyBeImportedVia("src/**").andShould().onlyBeImportedVia("!src/old/**").
  ```

  No baseline or comment takes the finding away, and while it stands the rule's other findings are not shown. Write the steps that it gives, with your own globs in them. If the rule then finds importers, they were there before, and the rule did not see them.

  The step with the `'!…'` keeps out all of the folder. To let its index in, write `.onlyBeImportedVia('!src/old/**', 'src/old/index.ts')` there.

  You are affected in `onlyBeImportedVia()`, where a glob that ends in `/**` stands above a `'!…'`: `'src/**', '!src/old/**'`, or `'**', '!src/old/**'`. Both have plain names, `*` or `**` between their slashes, and at most one `{a,b}`: of any other glob nothing is told. No preset has that condition.

  **What a glob matches is as it was, and a rule that can find an importer is not told this.** `'!src/old/**', 'src/old/index.ts'` allows everyone but the files of that folder, and its index, as it reads. These are as silent as before: `'!src/old/**', '!src/app/**'` lets everyone in, and `'src/app/**', '!src/old/**'` finds an importer in `src/old` alone.

  In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.

- b488a62: **A finding can go quiet, in an ES module under `node16` or `nodenext`** (bug 1251): an import of a package whose types stand in `@types/<name>` behind an `exports` list has a path now. `@types/react`, `react-dom`, `pg` and `markdown-it` are such. So a class that extends React's `PureComponent` is seen to extend `Component`, and `should().extend('Component')` reports it no longer. Nor does `onlyImportFrom('**/@types/react/**')` report the import.

  **A check that was green can turn red**, for the same reason: `should().notExist()` over the classes that `extend('Component')` finds, and `notImportFrom('**/@types/react/**')`. Every version from 1.0.0 passed these.

  ```ts
  // finds `class Card extends PureComponent`
  classes(p).that().extend('Component').should().notExist()
  ```

  **Who is affected:** a file that Node reads as an ES module (`"type": "module"`, or `.mts`) and an `import()`, under `"module": "node16"` or `"nodenext"`. Under `bundler`, and in a CommonJS file, nothing changes. A rule that names the package, as `notImportFrom('react')`, was right before.

- 5d6d991: A run says what its rules declare missing, and eess-py declares a glob of `files()` (plan 1248).

  **Every run lists what is declared**, on the terminal, in `--format github` and among the `notes` of `--format json`:

  ```
    the rules declare missing: `src/legacy/**` (`layers/no-legacy`)
  ```

  In `--format json` the rule's entry in `rules` has `declaredMissing`. Such an entry has no `of` in eess-ts. In a test, `declaredMissing` is on what `violations()` answers, and `finishPreset()` keeps it. `eess-ts doctor` and `diagnose()` do not tell of a layer that is declared, and its site in `globs()` says so.

  **In eess-py**, `.expect_missing()` takes a glob of `files()` as well as a name:

  ```python
  modules(p).should().not_import(files("app/legacy/**")).expect_missing("app/legacy/**")
  modules(p).should().not_import(files("app/v1/**")).expect_missing("app/v1/**", not_="app/v2")
  ```

  Such a glob failed the rule until now, with no way to say that it is meant; the finding names the declaration. A wrong declaration fails the rule as well: where no `files()` has the glob, where a file or a folder is there, and where a name one letter off is. `declaredMissing` in eess-py's JSON has each declared text, with 0 where no import was let by on it; until now it had only those with a count.

  **In both languages a declaration fails where it hides what is there**: `.expectMissing('legacy/**')` with a `src/legacy`, or `'packages/a/src/legacy/**'` in the project of `packages/a`. A glob is read from the project's folder, so the ban reaches none of it. The finding says what to write, and `not` takes a glob where another folder of that name is right: `{ not: '**/legacy/**' }`.

  **eess-py says of a glob that is written from a source root what to write instead**: `files("shop/legacy/**")` for `src/shop/legacy`, a folder's path or a module's name too. Such a rule was red before, for a glob that names no file.

- f33d9b5: **A check that was green can turn red**: `slices(p).assignedFrom({ app, infra }).should().notDependOn('ap')` passed, whatever imports `app` (bug 1208). A name that is no key of `assignedFrom()`'s map was left out, so one letter, or a layer renamed in the map alone, turned the rule off. In `notDependOn()` such a name is a finding of the rule now:

  ```
  notDependOn() names "ap", which is no slice of this rule: assignedFrom() defines "app" and "infra", so
  nothing is asked of that name and what it was written for passes. Write the name as assignedFrom() has it,
  or define the slice there.
  ```

  So is an order of which fewer than two layers are in the map, `respectLayerOrder('infra', 'ap')`, where the map has another that the order does not name: nothing is compared then. No baseline and no `.excluding()` takes the finding away, and what the other names find is shown beside it.

  You are affected where `notDependOn()` after `assignedFrom()` names something that is not in its map, or where an order has one layer in the map or none, and leaves out a layer that the map does have. In every other order a layer that is not in the map is passed over, as `respectLayerOrder()` always has: one order may be kept for several packages, one with a single layer too. A misspelt layer is passed over in the same way, so look at yours once. A slice that is in the map and holds no file is as it was, and so is every name after `matching()`, whose slices are the folders there are.

  In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.

- e8bfaba: `.expectMissing()` declares that what a rule forbids is not there: not yet, or no longer (plan 1248).

  ```ts
  modules(p).should().notImportFrom('src/legacy/**').expectMissing('src/legacy/**')
  modules(p).should().notImportFrom('src/v1/**').expectMissing('src/v1/**', { not: 'src/v2' })
  slices(p).assignedFrom(layers).should().respectLayerOrder('ui', 'data').expectMissing('data')
  ```

  It takes a glob of `notImportFrom()` or `onlyHaveTypeImportsFrom()`, a key of `assignedFrom()`, a layer of `crossLayer()`, or after `slices().matching()` a name in `notDependOn()` or `respectLayerOrder()`, each as the rule has it. It turns nothing off: an import of what is declared is found.

  A wrong declaration fails the rule, and no `.excluding()`, comment or baseline takes that away: where the rule names no such text, where a file, a folder or an import is there now, and where a name one letter off is there, `src/infra` for `src/infar/**`. If the text is right, `{ not: 'src/infra' }` says so. The name of a package, `knex`, is refused: a ban on one is never held to be dead.

  No rule that you have now is judged otherwise. Nothing asks for the declaration yet; a 2.0 may ask it of a ban whose target is nowhere, and you can write it before then.

  It needs the engine of this release: an older one refuses the step by its name.

- d014fc0: **A check that was green can turn red**: `notImportFrom('src/infra')` passed over every import from the folder `src/infra`, and said nothing (bug 1207). An import leads to a file and the glob names a folder, so it matched none; `notImportFrom('@acme')` matched no import of a package of that scope either. A rule that passes because of such a glob fails now, and says what to write:

  ```
  A glob of this rule's import condition names a folder, and an import leads to a file: "src/infra" matches
  the folder "src/infra", which exists, and no file, so it finds no import of what is in it. To name what is
  in it, write "src/infra/**" (as it is written in a rule file's string). If a package is meant, write its
  name.
  ```

  It is one finding for each such glob, and no baseline or comment takes it away. While it stands, the rule's other findings are not shown. Do what it says: write the glob that it gives, or, for a `'!src/infra'` beside another glob of `onlyImportFrom()`, add a step that forbids the folder. If the rule then finds imports, they were there before, and the rule did not see them.

  You are affected where such a glob is in `notImportFrom()`, `notImportFromWithOptions()`, `onlyHaveTypeImportsFrom()`, `mustNotDependOn()` or `typeOnlyFrom()`, in `importFrom()` in `.that()`, or in a `'!…'` of `onlyImportFrom()`. The `restrictedPackages` of `layeredArchitecture()` are not asked. Two forms are told: the path of a folder that is there, from the project's folder (`'src/infra'`), and a scope alone (`'@acme'`). An alias that only your bundler knows, `'@components'`, is read as a scope; there `'@components/**'` is what finds its imports.

  What a glob matches is as it was, and nothing is said where an import may be written as the glob is: `'**/infra'`, which finds `from '@acme/kit/infra'`; a path that starts as a package in your `package.json` or `node_modules` does, or as a module of Node; one that your `paths`, your `baseUrl` or a `declare module` gives. Nor of a pair that says a thing twice, `'@acme', '@acme/**'`, nor of a folder beside its own index, `'src/infra', 'src/infra/index.ts'`.

  In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.

- b653e32: `eess-ts doctor` and `diagnose()` tell of a ban that forbids nothing, and `explain` shows what a rule declares missing (plan 1248).

  **A check that was green can turn red**: `doctor` exits 1, and `diagnose()` has a finding of the kind `dead-glob` with the position `condition`, where nothing meets a glob in `notImportFrom()` or `onlyHaveTypeImportsFrom()`: no file that the project reads, no import of it, no installed package and no file on disk. Such a rule passes for good, whether the folder is gone or its name is misspelt:

  ```
  nothing meets "src/infar/**", so the rule forbids nothing by it: … "src/infra" is there (src/infra): if it is meant, write
  "src/infra/**". If it is right that nothing is there, not yet or no longer, declare it:
  .expectMissing('src/infar/**', { not: 'src/infra' }).
  ```

  A ban on a package is not told, installed or not: one name (`knex`, `eslint-*`), a scope (`@vendor/**`), or a path that begins with a name that no folder has (`moment/locale/**`).

  **Who is affected:** you run `doctor` in CI, or have a test that `diagnose(rules)` is empty. `check`, `.check()` and `checkAll()` say what they said.

  **What to do:** correct the glob, or declare it with `.expectMissing()`, which this release has too.

  `doctor` counts at the end what keeps the other globs alive, and lists each that only a file on disk meets, one that the project does not read: another checkout may not have it. In `--format json` that is `targets`, there where a rule forbids an import by a glob.

  `explain` shows a rule's `.expectMissing()`: `declaredMissing` in the JSON and in what `describeRule()` answers, and after the rule in the Markdown table and the agent's block. A rule that declares nothing reads as before.

- 1696814: **A finding can go quiet** (bug 1252): an import has a path now where the first condition of a package's `exports` names no file, or JavaScript without types. TypeScript goes on to the next condition there, and so does eess. A class that extends such a package's `PureComponent` is seen to extend `Component`, so `should().extend('Component')` reports it no longer. Nor does `onlyImportFrom('**/node_modules/svgo/**')` report an import of `svgo`.

  **A check that was green can turn red**, for the same reason: `notImportFrom('**/node_modules/svgo/**')`, and `should().notExist()` over the classes that `extend()` or `implement()` finds.

  Two forms of `exports` are common:

  ```jsonc
  // svgo, yargs, class-variance-authority, cytoscape: an ES module had no path
  { "import": "./dist/index.mjs", "types": "./dist/index.d.ts" }
  // @modelcontextprotocol/sdk: `…/sdk/types.js` had no path from any file
  { "./*": { "types": "./dist/esm/*.d.ts", "import": "./dist/esm/*" } }
  ```

  **Who is affected:** projects under `"module": "node16"` or `"nodenext"`, and fewer under `"moduleResolution": "bundler"`. Of 8,792 names that 1,457 packages export, 46 had no path from an ES module, 12 from a CommonJS file and 12 under `bundler`. A rule that names the package, as `notImportFrom('svgo')`, was right before.

- a3b4928: **A finding of `onlyImportFrom()` can go quiet** (bug 1240): `fs` and `node:fs` are one module now, whichever name a file writes and whichever the rule has. `onlyImportFrom('node:*')` reported `import 'fs'`, and `onlyImportFrom('fs')` reported `import 'node:fs'`. Both were wrong. The same goes for a requirement by `dependOn('fs')`, and for a glob with `!`, as `notImportFrom('!node:*')`.

  **A check that was green can turn red.** `notImportFrom('fs')` passed over a file that writes `node:fs`, and `notImportFrom('node:fs')` over one that writes `fs`. Each finds both now. So do `onlyHaveTypeImportsFrom()`, `restrictedPackages` of `layeredArchitecture()`, and `importFrom()` as a filter, which selects more modules, as `notImportFrom()` there selects fewer. In 108 configurations at hand, a ban on `fs` found 26 imports of 815.

  ```ts
  // finds `from 'fs'` and `from 'node:fs'`
  modules(p).that().resideInFolder('src/domain/**').should().notImportFrom('fs')
  ```

  A name is still a glob, and says nothing of what is below it: write `'fs/**'` to have `fs/promises` too. `node:test`, `node:sqlite` and `node:sea` have one name: `'test'` is a package. So has a name that an alias leads to a file of your project. Where the nearest `package.json` asks for npm's `buffer`, for a browser, `from 'buffer'` is that package, and `'node:*'` and `'node:buffer'` do not find it. A ban on `'buffer'` still finds `from 'node:buffer'` there.

  **A folder with the name of such a module is not meant** (bug 1279). The name that the file did not write is asked only of a glob that begins with a module's name, in letters or as a pattern: `fs`, `node:fs`, `fs/**`, `node:*`, `{fs,path}`, each also after a `!`. `'**/events/**'`, `'**/events'` and `'./events/**'` are paths, and a ban on your folder `src/events` does not find `from 'node:events'`. With a slash after it, `'events/**'` is a path too where your project has one that begins so: a folder `events` at its root or in `baseUrl`, or a key of `paths`. In braces each half counts by itself. What the file does write is matched as before, so `'**/events/**'` finds `from 'events'`.

  **If `notImportFrom('fs')` was there to have `node:fs` written**, it is red now for the files that write it. No glob says that any more: write a condition over the import's text, as the guide on modules shows under "To have the prefix written".

  A finding names the import as the file writes it, so a baseline keeps its entries. If a rule lists both names, it can stay as it is.

- 5c5a5c7: **A finding can go quiet** (bug 1255): a package that a key of `paths` matches has a path now also where that key leads to no file. So `onlyImportFrom('**/node_modules/zod/**')` no longer reports an import of `zod`, and `should().extend('Component')` no longer reports a class that extends such a package's `PureComponent`.

  **A check that was green can turn red**, for the same reason: `notImportFrom('**/node_modules/zod/**')`, and `should().notExist()` over the classes that `extend()` or `implement()` finds.

  ```jsonc
  // tsconfig.json: types of your own, for packages that have none
  { "module": "nodenext", "paths": { "*": ["./types/*"] } }
  ```

  With this, no import of an ES module led to a package, for eess looked in `types` alone. TypeScript goes on to `node_modules`, and so does eess.

  **Who is affected:** projects under `"module": "node16"` or `"nodenext"` with a key of `paths` that takes a package's name, as `"*"` or `"zod"`, and those under `"moduleResolution": "classic"`. A key as `"@/*"` takes none. A rule that names the package, as `notImportFrom('zod')`, was right before.

### Patch Changes

- 7883872: Every request to the native engine now says which form of its answers this package reads. Nothing you see changes. It is what lets a later engine tell an older package from a newer one, and answer it in a form it reads, or refuse by name, where until now it could be misread (plan 1203). Update the eess packages of a project together: a release before this one says nothing, and is answered in the first form.
- Updated dependencies [867a4a1]
- Updated dependencies [a9fe802]
- Updated dependencies [fbafe04]
- Updated dependencies [42efbcc]
- Updated dependencies [96ae59a]
- Updated dependencies [62d556d]
- Updated dependencies [b488a62]
- Updated dependencies [c995030]
- Updated dependencies [5d6d991]
- Updated dependencies [f33d9b5]
- Updated dependencies [e8bfaba]
- Updated dependencies [86a658d]
- Updated dependencies [d014fc0]
- Updated dependencies [b653e32]
- Updated dependencies [7883872]
- Updated dependencies [1696814]
- Updated dependencies [a3b4928]
- Updated dependencies [5c5a5c7]
- Updated dependencies [6555921]
- Updated dependencies [de186da]
- Updated dependencies [41e82ff]
- Updated dependencies [ae1e882]
- Updated dependencies [7e1671d]
  - @nielspeter/eess-binding@1.6.0

## 1.3.0

### Minor Changes

- 7d8a8f2: **Findings about what a class extends or implements can go quiet** (bug 1191): `extend()` and `implement()` follow a base through `export =`, a namespace and a name that is another name now.

  ```ts
  // the types of React end in `export = React`
  class Panel extends React.PureComponent {} // extends Component too
  ```

  A finding of `.should().extend('Component')` or `.should().implement(…)` on such a class goes, and one of a rule with `not(extend('Component'))`. It was wrong: the class has the base.

  A class is no longer selected by a base that two `export *` of one file give differently: the first of them has the name, as in TypeScript, which reports an error there. Before, the first that led to a class was taken.

  **A check that was green can turn red.** `classes(p).that().extend('Component')` selected no class that extends `React.PureComponent`, so a rule about such classes passed over them all. It selects them now, at any depth, as eess-ts 0.16 did and as the docs say. So does a rule with `extend()` or `implement()` where the base stands in a TypeScript or a declaration file and:
  - comes from a package whose types end in `export =`, React's among them, by a named, a default or a `* as` import;
  - is in a namespace: `N.Base`;
  - is taken by another name, in a TypeScript file: `const X = n.Base`, `import X = n.Base`, `const { Base: X } = await import('./n')`;
  - is an interface behind an alias with type arguments: `React.FC<Props>`.

  **Not followed yet** is a base that is declared by name or as a global, and Node's own modules are declared so: `class A extends Transform`, with `import { Transform } from 'node:stream'`, is found by `extend('Transform')` and not by `extend('Stream')`, which 0.16 found. In your project the same goes for a base in a `declare module 'x' { … }`.

  What a CommonJS file exports is not followed either, as in 1.3.0: `module.exports = { Base }`, `module.exports = Base`, `exports.Base = Base`. Nor is a member of a `const` that is an object, or a constant of a JavaScript file (bug 1197). 0.16 found these. So in a project of CommonJS files, a rule about the classes of a base still passes over a class that has it through another file.

  **Two faults are gone.** `implement()` ended the whole process where a class implements an alias that leads back to itself (`type P = P2`, `type P2 = P`). And a rule could run for minutes, or without end, where a base is not found behind barrels that hand each other on (`index.ts` has `export * from './a'`, and `a.ts` has `export * from './index'`), from five such files on.

  **A rule can be refused**, where a base is not found out after 200,000 names, or on a path of over 1,000 names, each a member of the next. The message names the files that took the most, and what to do. Nothing at hand comes near either; barrels do not do it, however many.

  `haveMaxExports()`, `exportSymbolNamed()` and `noUnusedExports()` see two more names of a namespace that an `export =` names: `M` of `declare namespace N.M`, and `z` of `export import z = N.a`.

  Who is affected: a project with rules on the base of a class, most of all one with React class components. To see which classes a rule selects now, run it once with `.should().notExist()`. In eess-ts since 1.0.0; the engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.

- b7fb019: **Findings go quiet**: an import of what is no source file, `import './button.css'`, is judged by the path it leads to, `src/ui/button.css`. It was known by its letters alone, which no glob with a folder matches (bug 1189). These no longer report such an import, where the path is one the rule allows:
  - `onlyImportFrom('src/**')`, and `notImportFrom('!src/**')`.
  - `strictBoundaries()`, of a feature's own `./button.css`.
  - `onlyImportFrom('./**')`. The `./` counts for nothing in a glob, and `**` is every path, so this rule reports no import at all now. It had only these. Write the folder: `'src/ui/**'`.
  - `dependOn('**/*.css')`, which is met by it.

  The same goes for `.vue`, `.svg`, a `.js` file that the project does not take in, an import with a query, and **an import that leads to no file at all**: `./legcay.js` leads into `src`, and that it is misspelt is for TypeScript to say (for an `import './legcay.js'` with no names only with `noUncheckedSideEffectImports`). To find yours: run your rules before and after you update, with `--format json`, and compare.

  **A check that was green can turn red**:
  - `notImportFrom('**/*.css')` finds `import './button.css'`. It found none, in every version of eess-ts.
  - `strictBoundaries()` reports shared code that imports a feature's stylesheet.
  - `notImportFrom('**/db/**')` reports an import that leads into `db` to a file that is not there, as after a folder is moved away.
  - `notImportFrom('**/setup.ts')` finds the import of a file of your own that has no `import` and no `export`.
  - `.that().importFrom('**/*.css')` selects the modules with such an import, and `onlyHaveTypeImportsFrom()` judges them.

  `./button.css` still matches too. An import by an alias (`@/ui/button.css`) is known by its letters alone, as before. A baseline knows the findings it knew. The message of a finding by a `!` glob names the path now, so an `.excluding()` written for `"./button.css"` needs the path.

  In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.

- 94f965f: **A finding you had can go quiet: a waiver in a hole of a template is read now** (bug 1176). eess-ts took a template for one literal, with all that stands in its `${ … }`. So `// eess-exclude <rule-id>: <why>` at the end of a line in there, as in a `className` over several lines, waived nothing, and nothing said so. It waives the line below it now, as everywhere in code. And a template type such as `` `/api/${string}/*` `` hides the waivers below it no more. In a Markdown file that a rule of eess-ts reports on, neither does a glob such as `src/*.ts` with a `*/` further down, nor an apostrophe on the waiver's own line.

  **To find yours:** `git grep -n eess-exclude` lists your waivers. The ones meant stand between a `${` and its `}`, below such a type, or in such a Markdown file. What a waiver excuses is listed in the run, under "suppressed by inline … eess-exclude comments".

  **And a run can turn red that was wrongly green.**
  - Two waived regions of one rule in one file could be read as one, where the end of the first and the start of the second each stood in such a hole. A violation between them, which nobody had waived, is said now.
  - In such a Markdown file a glob could join two regions the same way, and an example of a waiver in a code block could be taken for a waiver. eess-ts reads the file as eess-md does now. **If you meant a waiver inside a code block in earnest,** write `<!-- eess-exclude-start <rule-id>: <why> -->` above the block and `<!-- eess-exclude-end -->` below it. One line above the block is not enough: it covers the line of the fence.
  - A waiver written behind `#!/usr/bin/env node` on the first line is none.

  **`.vue` and `.svelte` files moved too:** the kernel reads their waivers now, without TypeScript's parse, which cannot read a page. Of 11,878 waivers in the scripts of 242 `.vue` files none changed. On the page itself a glob or a lone backtick can still hide the waivers below it.

  The engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.

- e92453f: **A check that was green can turn red**: `notImportFrom('./legacy*')` passed over every `import './legacy-api.js'`, and said nothing (bug 1181). An import is matched by the path it leads to, `src/ui/legacy-api.ts`, and a glob that starts with `./` or `../` matches no such path. A rule that passes for that reason alone fails now, and says what to write:

  ```
  A glob of this rule's import condition passes over the import it is written for: src/ui/page.ts:3 imports
  "./legacy-api.js", which leads to "src/ui/legacy-api.ts", and "./legacy*" is matched against that path and
  not against the text (4 imports are passed over so). To name "src/ui/legacy-api.ts", write "**/legacy*", or
  "src/ui/legacy*" for that folder alone
  ```

  It is one finding for each such glob, and no baseline or comment takes it away. While it stands, the rule's other findings are not shown. The same goes for `importFrom()` in `.that()`, `onlyHaveTypeImportsFrom()`, and a `'!./legacy*'` in `onlyImportFrom()` or `dependOn()`.

  What such a glob matches is as it was. Nothing is said where the rule's answer does not hang on it: where another glob of the rule answers for the import, the glob finds the import by its text (`'./button.css'`), or a predicate of the rule leaves the module out. A predicate that you wrote yourself, after `importFrom('./legacy*')` in `.that()`, is asked for this of each module that imports a `./legacy…` too. A finding of `onlyImportFrom('./legacy*')` or `dependOn('./legacy*')`, which reports such an import already, says in its `Fix:` line what to write.

  In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.

- d1addf3: **A finding can go quiet**: `beImported()` no longer says "is not imported by any other module" of a file that has no `import` and no `export`, where a module imports it, such as a `setup.ts` behind `import '../db/setup.js'` (bug 1190). The finding was wrong. To find yours: look among your findings of `beImported()`, or in your baseline, for such a file.

  **A check that was green can turn red**: where `src/ui/u.ts` has `import '../db/setup.js'`, for what `setup.ts` does, `respectLayerOrder()`, `notDependOn()` and `beFreeOfCycles()` of slices, `onlyBeImportedVia()` and the preset `layeredArchitecture()` see that import.

  TypeScript does not call such a file a module, and the rules that go from file to file passed over an import of it, in every version of eess-ts. They answer now as they do when the file holds an `export {}`.

  In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.

- 56f6174: **Findings about what a file exports can go quiet** (bugs 1180 and 1186): `export =` and CommonJS export what they name, and eess-ts did not take them so.

  ```js
  class Store {}
  function open() {}
  module.exports = { Store, open } // exports both
  ```

  The same holds of `module.exports = Store`, of `exports.open = open`, and of `export = Store` in a `.ts` or `.d.ts` file. A finding of `areNotExported()` or `beExported()` on such a declaration goes. So does one of `haveDefaultExport()` on a file with an `exports.default = …`.

  `noUnusedExports()` no longer reports two names nothing exports: the members of a namespace that an `export =` names, in a file with an `export *` of it, and those an ambient namespace leaves out of its `export { … }`.

  **A check that was green can turn red**:
  - Rules with `areExported()` over `functions()`, `classes()` and `types()` select such declarations now. They passed over a JavaScript file that exports by `module.exports` or `exports.x` alone. A rule of your own that asks a function for `isExported()` gets `true` for them.
  - A rule with `areNotExported()` whose every subject was such a declaration has nothing left to judge, and says so ("examined 0 subjects").
  - `haveMaxExports()` counts the names a CommonJS file exports (`exports.open = open`, `module.exports = { Store, open }`, a `static` of the class the module is), its JSDoc types, and the members of the namespace an `export =` names. It counted none of them. `exportSymbolNamed()` selects such a file, and `notHaveDefaultExport()` reports an `exports.default = …` (bug 1186).
  - `haveMaxExports()` and `exportSymbolNamed()` also see every name that a `declare module './b.js'` adds to a module, where an `export * from './b.js'` hands it on. If one of the names had an `export` before it, those without were left out (bug 1183).

  `areExported()` selects nothing for `module.exports = { Store, size: 1 }` or `{ Other: Store }`, where not every property is a name alone, nor for `exports.open = function open() {}`, as in eess-ts 0.16. `haveMaxExports()` counts the last and not the first two.

  Who is affected: a project whose rules judge JavaScript files (`allowJs`) that export by CommonJS, or that has an `export =`. One that judges vendored or compiled JavaScript can get many findings at once: leave those files out with `.excluding(…)` or a predicate on the folder, or write the baseline again. In eess-ts since 1.0.0; the engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.

### Patch Changes

- Updated dependencies [7d8a8f2]
- Updated dependencies [b7fb019]
- Updated dependencies [94f965f]
- Updated dependencies [e92453f]
- Updated dependencies [d1addf3]
- Updated dependencies [56f6174]
  - @nielspeter/eess-binding@1.5.0

## 1.2.0

### Minor Changes

- 4a0f468: **Findings about what a file exports can go quiet** (bug 1165), in declaration files and in a `declare global`. In a `.d.ts` file with an `import` or an `export`, TypeScript exports every declaration at the top, with the word `export` or without it. eess-ts took those without it for not exported:

  ```ts
  export function f(): number
  declare function g(): void // exported too
  ```

  A finding of `areNotExported()` or `beExported()` on such a declaration goes, and so does one that says that a class does not extend a base it takes from such a file by `import * as`.

  What stands in a `declare global { … }` is no export of its file, in a `.ts` file as in a `.d.ts`. `noUnusedExports()`, `haveMaxExports()` and `exportSymbolNamed()` took an `export interface Window` in one for such, and do no longer.

  **A check that was green can turn red**, for the same declarations:
  - Rules with `areExported()` or `exportSymbolNamed()` select them now.
  - `noUnusedExports()` reports those that no other file uses, so also a type that only its own file reads, as an `interface Options` for the function below it. An `export {}` in the declaration file says that only what has the word is exported, and that finding goes.
  - `haveMaxExports()` counts them, also in an ordinary `.ts` file with an `export * from` such a file.
  - `that().extend('Base')` and `implement()` select a class they passed over, whose base comes from such a file by `import * as`, or under another name through a barrel.
  - A rule with `areNotExported()` whose every subject was such a declaration has nothing left to judge, and says so ("examined 0 subjects").

  Who is affected: a project with declaration files of its own among its source files (`.d.ts`, `.d.mts` or `.d.cts`), or with an `export` in a `declare global`. A file with an `export { … }`, an `export * from`, an `export =` or an `export default` of a name exports what it says, as before. In eess-ts since 1.0.0; the engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.

- 5cf0a98: **A finding you had can go quiet: a waiver written in the braces of JSX is read now.** `{/* eess-exclude <rule-id>: <why> */}` is the one comment JSX has between two tags. eess read `//` alone, so such a waiver waived nothing, and nothing said so. It now waives the line after its braces close, in a `.tsx` file and in every JavaScript file.

  **To find yours:** `git grep -nE '/\* *eess-exclude'` lists those written on one line. Each names a rule by its id, and what it excuses is listed in the run, under "suppressed by inline … eess-exclude comments". One with no reason fails its rule, as a `//` waiver does.

  **And a run can turn red that was wrongly green.** Two waived regions of one rule in one file could be read as one, and a violation between them, which nobody had waived, was not said. It happened where a mark of a region was hidden: below a `//` comment that holds `/*`, as a glob does (`// as src/*.ts does`), with a block comment further down; or behind a JSX tag on its line (`</i> // eess-exclude-end`). A mark in either place is read now, so that violation is said. One inside a template's `${ … }` is still hidden (bug 1176): write it above the template. A waiver of one line hidden so did nothing, and does its work now.
  - A region goes from `{/* eess-exclude-start <rule-id>: <why> */}` to `{/* eess-exclude-end */}`, and the reason may run over several lines.
  - What eess says of such a waiver is written in braces too. `// eess-exclude …` between two tags is text on your page, not a comment.
  - Any other `/* … */` is still no waiver: before an attribute, or in plain code, write `//`.
  - The pages on waivers showed one above a method, which has not covered a finding inside it since 1.0. They show it above the line at fault.

- 16c7cea: **A finding you had can go quiet, with an eess-ts up to 1.2.0 on this engine.** The `*` at the start of a line inside a name of an `@import` in a comment is a comment there, `MultiLineCommentTrivia`, where it was an `AsteriskToken`. That concerns a function of your own that walks a comment's tokens, and no other rule. One that looks for the `AsteriskToken` finds it there no more. One that reports that comment is refused by name (`operation-not-read`), so its rule turns red. From the next eess-ts on it is an `AsteriskToken` again, and is found and reported as one: upgrade eess-ts if you have such a function.

  **eess-ts 1.0.0 to 1.1.0 read `*` as a name on the engine that came with kernel 1.1.1** (bug 1170). You have that pair if you installed or updated another eess package, or have no lockfile: every eess-ts of version 1 takes the newest kernel of version 1, and the kernel brings its engine.

  Who is affected: a project with an eess-ts before 1.2.0, a rule with a function of your own that reads the names of an `@import` in a comment, and such an `@import` written over several lines:

  ```js
  /**
   * @import {
   *   Allowed,
   *   Forbidden
   * } from './types.js'
   */
  ```

  `getName()` of each of the two answered `*`, so a rule that looks for `Forbidden` found nothing and passed. It answers the name again, and **a check that was green can turn red**.

  Two answers stay wrong there, both about an `@import` in a comment and both right in eess-ts 1.2.0 and later: `isTypeOnly()` of its import clause answers false, and a name written as a string (`{ 'a b' as x }`) comes with its quotes. Upgrade eess-ts if a rule of yours reads one of them.

- 6fae4ab: **A stylesheet, a text or an image imported with a query is judged no longer** (bug 1168). `import css from './a.css?raw'`, as Vite has it, made `a.css` a source file of the project, so a rule over `modules()` named it, or searched it for calls. `import './a.css'` never did. An import with a query (`?raw`, `?url`, `?worker`), or with a `#`, now leads where the same import leads without it: `./a.css?raw` to no file, `./w?worker` to `w.ts`, as before. An accepted finding on such a file can leave your baseline.

  `onlyImportFrom('./w?worker')` allows that import now, where it reported it: the import is known by its text too.

  **A check that was green can turn red**, in three places:
  - **`notImportFrom('./w?worker')` finds the import.** From 1.0.0 to 1.2.0 a relative import with a `?` or a `#` in it was known by its file's path alone. It is found by both now, by `notImportFrom('**/w.ts')` as before. The same for the other rules on what a module imports.
  - **Under `moduleResolution` `node16`, `nodenext` and `classic`, a file that is only imported with a query is judged.** `await import('./w.js?v=1')`, by which Node loads a module afresh, led to no file, so `w.ts` was passed over unless `files`, `include` or another import held it, and a rule on the path did not find the import.
  - **A rule on types is refused where the project has such a file.** TypeScript follows no import with a query, so its program does not hold `w.ts`, and `haveReturnTypeMatching()` over it ends in "the file is not in the program". Under `bundler` and `node10` it was so already; under the three above it is new, where the rule judged the other files and said nothing of `w.ts`. Name the file in the `files` or `include` of your tsconfig. The refusal says so now.

  **A known limit.** A mark in what a name leads to, and not in the import, leads to no file any more, as in TypeScript: `"imports": { "#w": "./src/w.ts?x" }` in `package.json`, or a target in `paths` such as `./src/w?worker` under `node10`. Write the target without the mark.

  The engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.

  eess-ts 0.16.0 followed no import with a query. A layer that may not import `./db/w` may not import `./db/w?worker`, so this one does.

### Patch Changes

- 4891913: **`check --watch` sees an edit saved while its first run goes on** (bug 1177). The watch began when the first run had ended, so its `✓` stood over a file that breaks a rule until the next save. It begins before that run now, and such an edit is run for as soon as the run ends, as in every later run.

  **A check that was green can turn red** by it, while you watch: an error in the first run that is no finding, such as a `--baseline` file that is not JSON, is printed. Before, the watch said `Watching for changes...` and nothing else.

  **A rule file that writes a watched file on every run now runs without end from the start.** It did before from your first edit on; the watch sees what the first run writes too now. Write the file only when its text differs, or outside `watchDirs`.

- Updated dependencies [4a0f468]
- Updated dependencies [5cf0a98]
- Updated dependencies [16c7cea]
- Updated dependencies [6fae4ab]
  - @nielspeter/eess-binding@1.4.0

## 1.1.1

### Patch Changes

- a32982b: The package holds its `CHANGELOG.md`, so what a release asks of you can be read in `node_modules` (bug 1166).
- **This version brings engine 1.3.0. If you use `@nielspeter/eess-ts`, upgrade it to 1.2.0 with it.** An older eess-ts takes the new engine as well, and then refuses a project with a file it cannot read to its end, which its own changelog does not say: see the 1.2.0 entry of eess-ts.

- Updated dependencies [d8a2e62]
- Updated dependencies [a32982b]
- Updated dependencies [58863ee]
- Updated dependencies [20cadcd]
- Updated dependencies [0457171]
- Updated dependencies [58863ee]
  - @nielspeter/eess-binding@1.3.0

## 1.1.0

### Minor Changes

- 6ed8b5d: `correspondence()` and `files()` in Python (plan 1075). The kernel's own rule is written in Python as it reads
  in TypeScript: `correspondence(left=, right=, key_by=, match_by=, suggest=)` with `be_complete()` and
  `preserve_relations()`, each side a selection (`SelectionDict`: its `elements`, its `label` and `identify`), and
  eess-crossvalidate's `files()` makes a selection of the files a glob names. It is a rule like any other, judged
  by `check()`, `warn()`, `violations()` and `eess check`. A function of the author's in it answers of every
  element it is asked about: what it raises, `CannotJudge` too, and an answer of another kind refuse the rule by
  name, and no element is passed over for it.

  A side may be what a rule selects: `select(label=, identify=)` among the filters of eess-md's, eess-gherkin's and
  eess-mermaid's rules hands back the elements they admit, each the dialect's own record, and refuses by name where
  a filter cannot judge one.

  Nothing of the npm packages changes: the builders are Python's. The versions move because a Python
  distribution has the version of the npm package it belongs to: `eess` gains the rule, `eess-crossvalidate`
  gains `files()`, eess-md, eess-gherkin and eess-mermaid gain `select()`, and each dialect hands the kernel's new names on (`SelectionDict` and `ElementInfo` are
  `eess`'s now, where eess-md had its own of the same shape), so each needs the kernel that has them.

- d1a1ad4: eess-py: `and_()`, `or_()` and `not_()` over predicates of your own (`define_predicate()`), imported from `eess_py`. The kernel judges each combination: a "no" decides `and_()` and a "yes" decides `or_()`, whatever another function could not judge (`CannotJudge`); where none decides, what could not be judged fails the rule at that element, under `not_()` too. Each function is asked in the order written, once of an element, and none after the one that decided. A rule that took the three from `eess` was refused before (``satisfy() was given a function with `chain` ``).

  `eess` for Python gains `eess.internal.Combining`, the plan writer of a dialect whose engine reads no combination, which eess-py now needs: the two are installed together. Nothing an npm consumer of `@nielspeter/eess` can observe changes.

### Patch Changes

- 3bb8523: `correspondence()` no longer passes an element over when a function you gave `preserveRelations()` answers a
  value of another kind than its type says (bugs 1076 and 1077). In every release since 1.0.0 a `left` that answered a text,
  `null`, `undefined`, a number or any other value that is no array was read as "related to nothing": nothing was
  compared for that element and the rule was green. The engine before 1.0 reported the relation, or threw. A
  `right` that answered so was read the same way, which made a finding of a relation its side has.

  TypeScript's types forbid each of these answers, so a typed rule file reaches them only where the answer is
  typed `any` (`JSON.parse`, an untyped import) or, for `null` and `undefined`, where `strictNullChecks` is off.
  A rule file in JavaScript reaches all of them.

  **A check that was green can turn red, though you changed nothing.** The rule is now refused, naming what was
  answered and what the function answers:

  ```
  eess-native declined rule "docs/related" (value-not-data): relations that are not a list: the text "x". In a correspondence, each function of `preserveRelations()` answers a list of texts for each element, an empty one for an element related to nothing. An answer of another kind is not read as none, since the rule would be judged without what it was asked of: correct the function.
  ```

  What to write: a list of texts, `[]` for an element related to nothing. A text is not read as its letters, nor
  as one relation; a `Set` is not read as its members; a list that holds anything but texts is refused too.
  What an honest answer means has not changed: `[]` is still an element related to nothing, and a `matchBy` is
  still read by its truth, so one that answers `'yes'` or `0` matches or does not as before.

  One more answer is refused, and here eess differs on purpose from the engine before 1.0, which read it as "no
  match": a `matchBy` that answers nothing, `undefined` or `null`. A function that ends without a `return` for the pairs that do not match
  has not said "no match"; read so, a rule whose only check is `preserveRelations()` compared nothing and was green.
  Write `return false`.

  A `keyBy` that answers no text was refused already, under a reason that named the wrong thing
  (`rule-kind-not-ported`); it is `value-not-data` now, with what a key is. In the engine, a host that answers
  the kernel's question whether a pair matches with anything but `true` or `false` is refused the same way,
  where it was read as "no match"; no rule written in TypeScript or in Python reached that.

- 06cc653: `eess check --help`, `eess baseline --help` and `-h` anywhere on the line print help and exit 0. Before, they were refused as an unknown option by a message that said to use `--help`. `eess baseline --output -h` and `eess check --baseline --help` print help too, where 1.0.0 took `-h` for the file's name; a file of that name is given as `--output=-h`. Each command prints its own help; `eess --help` prints every command's, now with a line for `--format`. Only the Python package's command changes: nothing an npm consumer of `@nielspeter/eess` can observe.
- Updated dependencies [08c3a5e]
- Updated dependencies [f493b9d]
- Updated dependencies [3bb8523]
- Updated dependencies [db2b738]
- Updated dependencies [ec417c4]
- Updated dependencies [1e72719]
- Updated dependencies [e4d7370]
- Updated dependencies [35dcd1a]
- Updated dependencies [45c886a]
- Updated dependencies [7e2d428]
- Updated dependencies [03070f1]
- Updated dependencies [5873833]
- Updated dependencies [16013a6]
- Updated dependencies [a1cd446]
- Updated dependencies [5d1dd7d]
- Updated dependencies [9d2f971]
- Updated dependencies [8d6e45a]
- Updated dependencies [98cf152]
- Updated dependencies [bf306a6]
- Updated dependencies [a7959db]
- Updated dependencies [6b4298e]
  - @nielspeter/eess-binding@1.2.0

## 1.0.6

### Patch Changes

- c396c01: A run lists two configuration findings that a reader can tell apart as two (bugs 0782 and 0621). `eess-ts check` and
  `checkAll` list a misconfiguration that several rules report once, and took two for one by their file, their rule and their
  subject alone: two failures of one code-block parser for two reasons, or two links on one line that eess-md cannot read, were
  one finding, and it said that it was reported twice. Their line, their message and their `Fix:` are compared too. A run that
  failed on such a finding may list more of them than before; no run that passed fails for it, and one that lists the same
  finding from many rules lists it once, as it did. The same holds of `eess-mermaid check` and of `dedupeConfigFindings`, which a
  script gate calls itself.
- Updated dependencies [ab9a023]
- Updated dependencies [c396c01]
- Updated dependencies
- Updated dependencies [40b0d2f]
- Updated dependencies [56d5186]
- Updated dependencies [c305bc9]
- Updated dependencies [56266d0]
- Updated dependencies [b919ba3]
- Updated dependencies [bff7921]
- Updated dependencies [4483de3]
- Updated dependencies [8e34589]
- Updated dependencies [c8e3010]
- Updated dependencies [18a7215]
- Updated dependencies [b34cdb0]
- Updated dependencies [d98506a]
- Updated dependencies [30d410f]
- Updated dependencies [a14c0bc]
- Updated dependencies [fd0b227]
- Updated dependencies [e79bb50]
- Updated dependencies [4542619]
- Updated dependencies [7ce13e6]
- Updated dependencies [ac8afe8]
- Updated dependencies [0da464d]
- Updated dependencies [452af9e]
- Updated dependencies [7de1c9f]
- Updated dependencies [2f01867]
- Updated dependencies [8603c8a]
- Updated dependencies [52a6e80]
- Updated dependencies [0ca7493]
- Updated dependencies [514acf7]
- Updated dependencies [fa26e6e]
- Updated dependencies [fb64610]
- Updated dependencies [452af9e]
- Updated dependencies [9e6cf33]
- Updated dependencies [eccae6b]
- Updated dependencies [2cdfe8a]
- Updated dependencies [f68fcc9]
- Updated dependencies [a3b6a91]
- Updated dependencies [23acd1c]
- Updated dependencies [4416c78]
- Updated dependencies [f42ef64]
- Updated dependencies [090ff67]
- Updated dependencies [f01eb33]
- Updated dependencies [a7c9129]
- Updated dependencies [6808404]
- Updated dependencies [14f8ea7]
- Updated dependencies [8aa71a2]
- Updated dependencies [11af9c9]
- Updated dependencies [f276b34]
- Updated dependencies [de6bfcb]
- Updated dependencies [54ce242]
- Updated dependencies [3b44154]
- Updated dependencies [36b28da]
- Updated dependencies [df5313c]
- Updated dependencies [694104c]
- Updated dependencies [96fa095]
- Updated dependencies [658cc46]
- Updated dependencies [64b0a8d]
- Updated dependencies [88e0d3c]
- Updated dependencies [5f5d69b]
- Updated dependencies [b241436]
- Updated dependencies [2ea2e99]
- Updated dependencies [3ce5f32]
- Updated dependencies [c001775]
- Updated dependencies [93faab7]
- Updated dependencies [eb93a41]
- Updated dependencies [6e12e44]
- Updated dependencies [6fc8d47]
- Updated dependencies [a832a20]
- Updated dependencies [e4d1324]
- Updated dependencies [7ef5314]
- Updated dependencies [48a72bd]
- Updated dependencies [93329fc]
- Updated dependencies [aca2448]
- Updated dependencies [aa4e3d0]
- Updated dependencies [b34a7d7]
- Updated dependencies [bc0e810]
- Updated dependencies [84950b2]
- Updated dependencies [16476ff]
- Updated dependencies [ea777c2]
- Updated dependencies [e0fb738]
- Updated dependencies [10e91ff]
- Updated dependencies [3e84fbe]
  - @nielspeter/eess-binding@1.1.0

## 1.0.5

### Patch Changes

- 6f5a5f6: `--changed`, and `check({ diff: diffAware() })`, now keep the findings in a changed file whose name
  git writes in quotes (bug 0812): a name with a letter outside ASCII (`café.ts`), a `"`, a `\` or a
  control character. Up to eess-ts 1.0.5 (the kernel `@nielspeter/eess` and `@nielspeter/eess-binding`
  1.0.4), such a run dropped **every finding** in that file: git writes the name as
  `"caf\303\251.ts"`, and the filter took that text for the path. It printed that the findings were
  "outside the N changed files", and `eess-ts check --changed` exited 0.

  **A check that was green can turn red.** Who is affected: a run with `--changed` (or a `diff` from
  `diffAware()`) on a branch that changes such a file. In eess-md it is a document with such a name.

  **What to do now:** if your repository has files with such names, upgrade, then run the check once
  without `--changed`: a finding it shows in one of them was hidden by every `--changed` run before. If
  you set `core.quotePath` to `false` in git to work around this, you no longer need it for eess.

  A changed file whose name starts or ends with a space is now kept too.

  eess-mermaid, eess-gherkin and eess-crossvalidate get the fix through `@nielspeter/eess`.

- 6db54c5: A regular expression with a repeated group inside a repeated group is now matched as JavaScript
  matches it (bug 0905). Up to eess-ts 1.0.5 (the kernel `@nielspeter/eess` and
  `@nielspeter/eess-binding` 1.0.4, and every dialect on them), such a pattern could:
  - **match a name it does not match.** `/^(?:(?:aa|a)?){2}$/` takes at most four letters, and
    `classes(p).that().haveNameMatching(…)` with it also selected a class `aaaaa`. In a selector the rule
    then judged a subject it should not have; in a condition it passed a name it should have reported; in
    `.excluding()` it waived another finding.
  - **never end.** `/(?:(a|)?)*b/` over a class `aaaac`, or `/^((app|lib|)?\/?)*\.txt$/` over
    `app.models`: the run hung and its memory grew, naming no rule and no pattern.
  - **miss a name it matches**, rarely.

  **A check that was green can turn red, and one that was red can turn green.** Who is affected: a rule
  whose pattern has a group with `*`, `+`, `?` or `{…}` that holds another such group, where the inner
  one can match in more than one way or can match nothing. So is a path glob with one extglob inside
  another, such as `+(b|?(*(a)|b))`; other globs are not. `resideInFile('**/src/+(b|?(*(a)|b)).ts')` over
  a project with a `src/aac.ts` never ended; it now passes that file over, as picomatch does. Any other
  pattern answers as before.

  **What to do now:** upgrade and run your checks. A new finding under such a rule was hidden before; one
  that is gone came from the wrong match. A pattern that is slow in JavaScript itself, such as
  `/(a+)+$/`, is still slow here.

  eess-gherkin and eess-crossvalidate get the fix through `@nielspeter/eess`.

- 576c2a7: A project that holds a source file eess-ts cannot read is now refused, and every rule over it fails
  (bugs 0910 and 0945). Up to 1.0.5 such a file was in the project with nothing in it: every rule passed
  over its code, nothing said so, and `eess-ts check` exited 0.

  **A check that was green can turn red, though you changed nothing.** Who is affected: a project that holds
  - a file the user who runs eess-ts may not read, whether `files` or `include` in the tsconfig takes it in
    or only an import or a reference reaches it;
  - a file the tsconfig takes in, in a folder that user may list but not enter;
  - a file whose name is not UTF-8;
  - a name in the tsconfig's `files` that is not there, or that is a folder.

  `tsc` fails on most of these (`TS6053`), but not on all: it accepts `import './x.js'` over a file it cannot
  read. As before are: an import of a file that is not there, one that leads into a folder the user may not
  enter, and a package's file in `node_modules`.

  The failure names the file, says what the system says, and what to do:

  ```
  Architecture Violation [1 of 1]

    Rule: eess-ts: rule file

    no-eval could not be judged, so it enforced nothing in this run: eess-native declined rule "no-eval" (source-file-not-read): /app/tsconfig.json: this project holds a source file that cannot be read, so no rule can judge the project: EACCES: permission denied, open '/app/src/pay.ts'
    arch.rules.ts:1 — no-eval
    Fix: give the user who runs eess-ts permission to read the file and to enter its folder. If no rule should judge it, take it out of the project instead: in the tsconfig, and by importing it from no file of the project.

  ✗ eess-ts — 1 rule across 1 file · 1 of 1 rule failing · 1 violation (193ms)
  ```

  `eess-ts check` reports it once for each rule and exits 1. `.check()`, `.warn()`, `.violations()`, the
  presets and `collectViolations` throw an `ArchConfigError`, and so do eess-crossvalidate's bindings that
  read a TypeScript project. It cannot be waived, no baseline takes it, and `--changed` keeps it.

  A large project is slow to fail this way, because each rule reads it again: 40 rules over 3,450 files took
  61 s, and 5 s where every file can be read. It has not hung.

  **What to do now:** upgrade and run your checks. Where one fails this way, do what its `Fix:` line says:
  let the user who runs eess-ts read the file, rename it, correct `files`, or take the file out of the
  project: in the tsconfig, and in what imports it. Then read the findings: a rule may have one in that file
  that was never shown.

  Two smaller changes come with it, both as `tsc` does it. A name in `files` with no extension (`"src/app"`)
  is the file with `.ts`, `.tsx` or `.d.ts` added. A named pipe with a source file's name is passed over;
  the run used to wait on it for ever.

- 80311aa: A rule judged after the process changed folder now answers for the folder its project, feature set or
  diagram was made in, and a binding for the folder each of its inputs was made in (bug 0971). eess-md's
  own rules are not fixed: see below. Before, a value made from a relative path
  (`project('tsconfig.json')`, `workspace([…])`, `features({ roots })` with no `cwd` or a relative one,
  `diagram('d.mmd')`) was read again at each `.check()` from the folder the process stood in by then. Where
  that folder held clean files of the same paths, the rule passed over them, and nothing said which folder
  was read.

  **A check that passed can fail, though you changed nothing.** Who is affected: a process that makes a
  value in one folder and judges a rule over it after `process.chdir()`: a test that runs after another
  test changed folder, a runner that visits several packages in one process, a script that enters a folder
  before it checks. Such a rule is now judged over the files the value was made from. Where those files are
  gone, it fails or is refused. A process that never changes folder sees no difference.

  What changes, per package:
  - **eess-ts**: `project()` and `workspace()` keep the tsconfig paths as they resolved when called. A
    finding's `file` was absolute and is; the terminal shows it from where the process stands
    (`../a/src/x.ts`). `project(<absolute path>)` after `project('tsconfig.json')` of the same file is now
    right too.
  - **eess-gherkin**: `features()` keeps its folder. With no `cwd`, a finding's `file` is absolute, as
    before. With a relative `cwd`, it is written under that `cwd` as before while the process stands in the
    folder the set was made in, and from another folder it leads back to the file from there
    (`../a/g/x.feature`), where `g/x.feature` would name another file.
  - **eess-mermaid**: `diagram(<path>)` keeps its folder; a finding's `file` is the path as given in the
    folder it was made in, and leads back to it from another (`../a/d.mmd`). A diagram given as its own text
    is as before.
  - **eess-crossvalidate**: every binding judges each input in the folder that input was made in, a
    `corpus()` too: a binding read a corpus made with no `cwd`, or a relative one, from the folder the
    process stood in.
  - **eess-md**: `corpus()` now records its folder for the bindings above. **eess-md's own rules are not
    fixed after a change of folder.** They judge the documents of the folder the corpus was made in, but a
    corpus made with a relative `cwd` (`cwd: 'docs'`) then reads two things from the folder the process stands
    in: a waiver comment in that folder's `docs/x.md` waives the finding, and a pointer (`src/a.ts:9`) is
    checked against that folder's file. Either can make a rule pass that should fail. Its finding's `file`
    (`docs/x.md`) names that folder's document too. A corpus made with no `cwd`, or an absolute one, is right.
    Until it is fixed: give `corpus()` an absolute `cwd` if your process changes folder.
  - **The command lines** `eess-ts` and `eess-mermaid` stand in the folder the run began in for every rule
    file and every rule. Every rule file, given as an argument or in the config's `rules`, is looked for from
    there, and a relative `project('tsconfig.json')` or `diagram('d.mmd')` in it is the one there. Before, a
    rule file that called `process.chdir` as it loaded moved both for the rule files after it:
    `eess-ts check mover.rules.ts plain.rules.ts` could judge another folder's rule file, or this folder's
    rule file over another folder's project, and exit 0.

    **What changes for a rule file that moves the process on purpose:** its move lasts through its load, not
    through its rules. If a rule file calls `process.chdir()` as it loads (often
    `process.chdir(import.meta.dirname)`) and a predicate, a condition or a lazily made value of its own reads
    a relative path while the rule is judged (`./allowlist.json`), that read was from the folder the file
    moved to and is now from the folder the command was run in. It reads another file, or throws where none is
    there. What to do: name such a file by an absolute path (`path.join(import.meta.dirname, …)`), or read it
    as the rule file loads.

    **A limit:** the working directory is one for the whole process. A rule file that leaves a timer which
    moves the process later (`setTimeout(() => process.chdir(…))`) can still move a later rule file that
    awaits at top level before it names its project, and such a run can pass over the wrong folder. Not fixed.

  - **eess** (the kernel): the plan a rule is judged by is written with these paths from where the process
    stands. No public API changes.

  **What to do now:** upgrade and run your checks. If one fails that passed, read its findings: they are in
  the folder the value was made in, which the rule never judged after the change of folder.

- Updated dependencies [6f5a5f6]
- Updated dependencies [6db54c5]
- Updated dependencies [576c2a7]
- Updated dependencies [26762bd]
- Updated dependencies [e8c3d28]
  - @nielspeter/eess-binding@1.0.5

## 1.0.4

### Patch Changes

- da034b2: A waiver comment with no reason is now a finding of the rule it names, and of no other (bug 0815).
  Up to eess-ts 1.0.4 (the kernel `@nielspeter/eess` and `@nielspeter/eess-binding` 1.0.3, and every
  dialect on them), `// eess-exclude other/rule` with no reason also failed **every other rule** with
  a finding in the same file, under that rule's id, and its Fix said
  `Add a reason: // eess-exclude <that rule>: <why>`. Followed as written, that remedy rewrote the
  waiver of `other/rule` into a waiver of the other rule, which then excused that rule's real finding
  on the next line, and the build went green.

  **Who is affected:** a file holding a waiver with no reason, checked by more than one rule with an
  id. If you followed such a Fix, the waiver now names the wrong rule: look for a
  `// eess-exclude <id>: <why>` whose reason you wrote to clear that finding, and check it names the
  rule it was meant for. The finding of the rule the waiver names, and its Fix, are unchanged.

  **Some red runs now pass.** A run whose only error was another rule's copy of a reasonless waiver
  now exits 0: for example a rule marked `.warn()` or `.asSeverity('warn')` in a file that holds
  `// eess-exclude <some id>` with no reason, where `<some id>` is mistyped, belongs to a rule in
  another rule file, or names a rule not in this run. Such a run failed before only because the warn
  rule was handed that waiver's error; now nothing in the run reports the waiver, because it waives
  nothing in it. If your CI turns green on this upgrade, look for such a waiver and fix or delete it.

- 09615e4: A waiver comment that covers a finding no waiver can suppress (a predicate's cause, an instrument
  that ran out, a finding a condition marks `bypassFilters`) is no longer said to be stale (bug 0817).
  It now says:

  ```text
  [eess] Exclusion comment for '<id>' at <file>:<line> covers a finding no waiver can suppress, so it waived nothing; it is not stale. That finding is not a verdict on the code: it says this rule could not judge what it names, and waiving it would pass what was never checked. Fix the cause its Fix: line names; the waiver applies again once the rule can judge that line.
  ```

  A waiver that reaches no finding is still called stale, as before.

- 3c16f70: `--changed`, and `check({ diff: diffAware() })`, run from a folder below the repository's top level
  now keep the findings in the files the branch changed (bug 0811). Up to eess-ts 1.0.4 (the kernel
  `@nielspeter/eess` and `@nielspeter/eess-binding` 1.0.3), such a run kept **no finding** and passed.
  git names each changed file from the top level wherever it runs, and the filter read the names from
  the working directory, so from `packages/app` it looked for `packages/app/packages/app/src/bad.ts`.
  It printed that the findings were "outside the N changed files", and `eess-ts check --changed`
  exited 0.

  **Who is affected:** a run with `--changed` (or a `diff` from `diffAware()`) whose working directory
  was not the repository's top level: a workspace package's folder in a monorepo, a script started from
  `src`, and a pre-commit hook that changes into a package's folder first, in the main work tree or in
  a linked worktree (where git gives every hook `GIT_DIR`). A run from the top level was right, and is
  unchanged.

  **What to do now:** upgrade, then run the check once without `--changed` from that folder: a finding
  it shows was hidden by every `--changed` run there before, in CI and in a pre-commit hook alike.

  The filter now reads git's changed names the same way whatever your git configuration says:
  `diff.relative` set no longer changes which files count as changed. Where it cannot tell the work
  tree's top level, it filters nothing and says why, as it does where git fails:
  - inside `.git`:
    `[eess] Could not read git's changed names against 'main' (the working directory is not inside a work tree). All violations will be reported.`
  - with `GIT_DIR` set and no `GIT_WORK_TREE`, from a folder whose own repository is another one (or
    none): the same line, naming that cause. Set `GIT_WORK_TREE` there.

  Outside any repository nothing changes.

  A changed file whose name git quotes (a byte outside ASCII, such as `café.ts`) is still never one of
  the run's, from any folder: bug 0812, not fixed in this release. Until it is,
  `git config core.quotePath false` keeps such names unquoted; a name holding a `"`, a `\` or a control
  character is quoted regardless, so run without `--changed` where such names change.

- Updated dependencies [da034b2]
- Updated dependencies [09615e4]
- Updated dependencies [3c16f70]
  - @nielspeter/eess-binding@1.0.4

## 1.0.3

### Patch Changes

- ced88de: Uses `@nielspeter/eess-binding` 1.0.3, the engine this release ships: eess-ts's and eess-md's fixes in it
  reach a project that installs the kernel alone.
- Updated dependencies [2785b17]
- Updated dependencies [2785b17]
- Updated dependencies [2785b17]
- Updated dependencies [2785b17]
- Updated dependencies [2785b17]
  - @nielspeter/eess-binding@1.0.3

## 1.0.2

### Patch Changes

- c2f904d: eess's exported formatters (`formatViolations`, `formatViolationsPlain`, `formatViolationsJson`,
  `formatViolationsGitHub`) cost less than half of what they cost on 1.0.1 (over 100 findings,
  `formatViolationsJson` from about 510 µs to about 120 µs, bug 0710): the engine reads the findings once,
  straight from the request, writes the JSON report as it makes it, and hands the report back beside its
  answer line rather than escaped into it. Every report is the same.
- c2f904d: A predicate's `test()` asked of an element eess-md cannot name (an element of a document's own lists,
  such as `doc.sections`, or one whose selection holds another just like it) is refused, as in 1.0.0, and
  the refusal now says what to write instead: put the predicate in a rule over the elements meant, on
  a builder that judges it (`<builder>(c).that().satisfy(p)`, such as `sections(c)` for a section), or
  ask `test()` of an element that builder's `select()` returned (bug 0696). `Predicate.test()`'s doc
  says a dialect may refuse an element it cannot name, and that its own docs say which. The 1.0 migration page names
  both, and files a change 1.0.0 left unnamed: in a document that opens with a byte order mark, every
  offset of `doc.root`'s nodes counts the mark, one more than 0.22's (bug 0697).
- Updated dependencies [c2f904d]
- Updated dependencies [c2f904d]
- Updated dependencies [c2f904d]
- Updated dependencies [c2f904d]
  - @nielspeter/eess-binding@1.0.2

## 1.0.1

### Patch Changes

- 4c0393e: `isCI()` and `detectFormat()` hand the engine only the environment variables it reads, as every request
  already does, not the whole environment (bug 0704): about 13 µs a call where they took about 70. They
  still read the environment as each call is made.
- 4c0393e: `resolveLink(link, corpus)` with the default options, on a corpus `corpus()` loaded, answers from what
  the engine answered for every link of the link's document and kept with the corpus (bug 0698): after the
  first call into a document a call costs about 2 µs (eess-md 1.0.0: about 95 µs; 0.19.0: about 2), flat in
  the corpus's size. The engine answers a batch of documents in one request; a pass over every link asks a
  few batches, however few documents hold links. Answers do not change, and each call hands out its own: an
  answer read from a file outside the corpus is asked again every time, as before; other options, and a
  corpus assembled by hand, are asked as before, and options the engine refuses are still refused. The
  kernel's `@nielspeter/eess/internal` gains the one mechanism dialects keep such answers with
  (`NativeKeptAnswers`, one method, `answer`).
- Updated dependencies [4c0393e]
- Updated dependencies [d269d40]
- Updated dependencies [4c0393e]
- Updated dependencies [4c0393e]
- Updated dependencies [4c0393e]
- Updated dependencies [4c0393e]
  - @nielspeter/eess-binding@1.0.1

## 1.0.0

### Major Changes

- 092c257: `withSourceEmpty(loadedNothing, receipt)` on `@nielspeter/eess/internal` (plan 0652): the one owner of
  the rule that an input which loaded nothing is reported once. `correspondence()` and
  eess-crossvalidate's presets now use it in place of their own copies, which are removed; no finding
  or receipt changes for them. Over nothing examined it keeps the receipt's own evidence (`undecided`,
  `declaredEmpty`, `notRun`); beside a non-zero `examined` it returns the merge's result.
  eess-crossvalidate needs this kernel version for the new internal import.
- 6decf3e: `TerminalBuilder` and `RuleBuilder` are documented as no extension contract (ADR-025 clause 9). They stay exported, because eess's own dialects build on them, but a builder written outside eess that subclasses them is not supported, and their protected members, abstract methods and `RuleBuilder`'s `<T, P>` signature may change in any release without a breaking changeset. The kernel's tests that played such an outside dialect are removed with the contract. Nothing a rule built with eess's own builders reports changes.
- 6decf3e: A rule the native engine faulted on no longer fails every rule after it in the same process. A
  fault (a panic in the engine) is still reported on the rule it happened in, as
  `eess-native faulted on rule "…" (panic): …`, a failure against the engine; the handle that faulted
  is then dropped, and the next rule is judged on a new one, which loads its project or corpus again
  (finding 6085). Before, every later rule of the process, and every later test of a test file,
  failed with `(earlier-panic)` in place of its own verdict.
- 6decf3e: **Breaking (@nielspeter/eess):** every rule of every dialect is judged by eess's native engine, a
  compiled library the kernel loads from its new dependency `@nielspeter/eess-binding` (0.1.0). No
  JavaScript engine is left to judge in its place. Verdicts, findings and reports are the same as
  before.
  - `@nielspeter/eess-binding` installs the library for your platform through its optional
    dependencies. This release ships it for Linux on x64 and arm64 with glibc, and for macOS on arm64.
    An install that leaves optional dependencies out (`npm ci --omit=optional`, `--no-optional`)
    leaves the library out too.
  - Where no library loads (another platform, such as Windows, macOS on Intel or Linux with musl, or
    an install without optional dependencies), every rule fails with an `ArchConfigError`,
    `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found, the
    platforms the release ships and what to do. No rule passes without being judged.
  - The library is loaded at the first rule a process runs, not when eess is imported.

  To migrate: run eess, locally and in CI, on one of those platforms with optional dependencies
  installed; in CI, a glibc image (`node:24`, `node:24-slim`) in place of an Alpine one. Getting
  Started's "The native library" says how to check an install.

- 6decf3e: **Breaking:** a rule whose `.excluding()` suppresses every violation it found now fails, with an
  unsuppressable configuration finding, unless the rule declares it with the new
  `.expectAllExcluded()` (bug 0233). Before, such a rule passed and said nothing, and a catch-all
  exclusion (`.excluding(/.+/)`) passed whatever the code did. Every builder of the family has the
  declaration (`TerminalBuilder` in `@nielspeter/eess`, and eess-ts's builders), so the change reaches
  eess-md, eess-mermaid, eess-gherkin and eess-crossvalidate rules too.

  ```text
  this rule found 2 violation(s) and its .excluding() suppressed every one of them, so its pass
  reports nothing it found; an exclusion that matches everything would keep it passing whatever the
  code does. If each excluded finding is an exception you accept, declare it with
  .expectAllExcluded(); otherwise narrow the exclusions to the findings you mean to accept.
  ```

  What to do: on an allow-list rule (`modules(p)….should().notContain(…).excluding('the one file
allowed to')`) whose every current finding is an accepted exception, add `.expectAllExcluded()`
  after `.excluding(…)`; a finding no exclusion matches still fails the rule. A rule that finds
  nothing, or whose exclusions leave a finding, is not affected. `silent()` does not stand in for
  the declaration.

- 6decf3e: **Breaking (@nielspeter/eess-ts):** six answers eess-ts gave wrongly are fixed. Each can change a
  finding a rule reports:
  - **A class or function body finding is anchored at the offending code** (bug 0304). The finding of
    `notContain`, `useInsteadOf` and the `no…` body conditions on `classes()` and `functions()` now
    carries the line its message names (`… at line 9`), as the `modules()` variant always did; it
    carried the class's or the function's own line. An inline `// eess-exclude <rule-id>: <reason>`
    covers the line after it, so a single-line waiver written above the class or function no longer
    covers such a finding: move it above the offending line, or fence the body with
    `eess-exclude-start` / `eess-exclude-end`. A baseline is not affected (it keys body findings by
    their identity, not their line).
  - **`export * as ns from`, and `export { ns }` of `import * as ns`, are judged by uses of `ns`**
    (bug 0671). `noUnusedExports()` reported such an export used or unused by the first statement of
    the module it names; it is now used where another file imports, re-exports or reads `ns`. Expect
    findings on exports of whole modules nothing imports, and none on ones that are.
  - **An ES module's imports resolve as TypeScript resolves them** under `node16` and `nodenext`: an
    `.mts` file, or a `.ts` file whose `package.json` says `"type": "module"`, resolves its imports in
    ES module mode (no extension added, no folder `index`, a package's `exports` read under `import`),
    and a `.cts` file or one of a CommonJS package in CommonJS mode, also under `bundler` in
    `node_modules`. A module edge, the files of a project and every rule over imports follow.
  - **A CommonJS module's exports are judged whatever comes first**: the first module a rule asked
    had none when the type checker did not exist yet, so findings came and went with rule order.
  - **A `.json` module of several values is searched**, value by value: an `expression()` or
    `comment()` search of one failed the rule file with `Debug Failure. False expression.`.
  - **A structural condition handed to `functions()`, `calls()` or `jsxElements()` is refused by name**
    (`notExist`, `beExported`, `conditionHaveNameMatching`, `conditionResideInFile`,
    `conditionResideInFolder` from the package root): an `ArchConfigError` that names the condition and
    the function's own one to use (`functionNotExist()`, …), whatever the rule selects. It threw
    `node?.getKind is not a function` over a matching element and passed over none.

  `@nielspeter/eess`: its host reads the engine's refusal as the `ArchConfigError` it names.

- 6decf3e: A rule with more violations than one function call takes arguments is reported, not a crash (bug 0667's audit). On Node 24 a call can take about 120,000 arguments, fewer the deeper it is made, and the host appended a rule's violations with a spread (`push(...violations)`), one argument each: `check()`, `violations()`, `checkAll()`, `collectViolations()` and `eess-ts check` over a rule that found more threw `RangeError: Maximum call stack size exceeded`. They are appended one at a time now, and so are the rules a rule file exports in `eess-ts doctor`, the declarations of one exported name, and the rules `strictBoundaries()` makes per boundary folder found on disk.
- 6decf3e: **Breaking:** legacy names and compatibility copies are removed. None of them did anything the form
  named below does not:
  - **@nielspeter/eess-ts:** `/presets` no longer re-exports the kernel's preset seam. Import
    `dispatchRule`, `finishPreset`, `validateOverrides` and the types `PresetReportOptions`,
    `ReportMode`, `CollectResult`, `RuleSeverity`, `PresetBaseOptions` and `PresetDelivery` from
    `@nielspeter/eess-ts`; the presets themselves stay on `@nielspeter/eess-ts/presets`.
  - **@nielspeter/eess-md:** the type `TableRowContext` is removed; write `MdRow`, which it was.
    `/internal` no longer exports `unterminatedFence`, `SetAside` or `ParseMemoStats`.
  - **@nielspeter/eess-mermaid:**
    - `fromDiagram()` and its types `BridgeOptions`, `BridgeOutput`, `BridgeRule`,
      `BridgeRuleAllowedEdge`, `BridgeRuleForbiddenEdge` and `BridgeRuleInheritance` are removed. Bind
      a diagram to code with eess-crossvalidate's `diagramMatchesCode`.
    - `MermaidUnitParseError` is `MermaidParseError`, and its message starts
      `eess-mermaid parse failed:` where it started `MermaidUnit parse failed:` (so do the findings
      that quote it, in eess-mermaid and eess-crossvalidate). It is exported from the root only.
    - The command line no longer looks for `mermaidunit.config.ts` or `mermaidunit.config.js`; name
      the file `eess-mermaid.config.ts` or `eess-mermaid.config.js`.
  - **@nielspeter/eess:** `/internal` no longer exports 14 names nothing in the family imports
    (`commentSuppressionNotice`, `suppressionNotice`, `SharedCliConfig`, `assertHomogeneous`, `kleene`,
    `negatedTest`, `negatedTwoValued`, `combinedTest`, `matcherOf`, `Door`, `nativeFiltered`,
    `nativeExecuted`, `NativeRunState`, `NativeFilterContext`), nor the 41 helpers the TypeScript
    engine shared through it, whose work the native kernel now does: `activeNotice`, `assertionLessViolation`, `bold`, `commentSuppressions`, `countDeclaredGlobs`, `cyan`, `dim`, `disambiguateIdentities`, `discoverIdentityRoot`, `discoverNamedRepository`, `escapeGitHub`, `evaluateConditions`, `globTextFault`, `gray`, `hashViolation`, `identityCollisions`, `isAnchored`, `isFaultPosition`, `isProjectRelative`, `isSilent`, `marksAssertsCardinality`, `normalizeIdentityText`, `notExistCondition`, `pathSuffixIndex`, `portableSubjectOf`, `portableTokens`, `recordCommentSuppression`, `recordEdgeCoverage`, `red`, `remedyRepeatsMessage`, `repoRelativeCorrection`, `resetDiffDisclosureForTests`, `resetIdentityCollisions`, `severityFor`, `toPortablePath`, `toPosix`, `undecidedViolations`, `uniqueByCondition`, `UNSUPPRESSABLE_MECHANISMS`, `walkFiles` and `yellow`.
  - **@nielspeter/eess-crossvalidate:** a diagram that does not parse is reported with the new
    message above.
  - **@nielspeter/eess-crossvalidate** and **@nielspeter/eess-gherkin** ship these breaks to whoever
    installs them, through their dependencies on the packages above.

  To migrate: a rule file or tool that imports one of them fails to load or compile, naming it;
  change the import or the name as above. Verdicts do not change.

- 6decf3e: `check --watch` re-runs when a folder is moved or renamed into, out of or within a watched directory, and after a watched file (a rule file) is saved by renaming a new file over it, as many editors save (bug 0676). A moved folder was reported by its own name, which no file pattern matches, and on Linux the events of the files a moved-in folder brings were dropped; a watched file was watched by its inode, so after such a save no later edit was seen until the watch was restarted.

### Patch Changes

- Updated dependencies [91b9d29]
  - @nielspeter/eess-binding@1.0.0

## 0.12.0

### Minor Changes

- fa31494: **Breaking (@nielspeter/eess):** a check whose input loaded nothing reports it instead of passing over nothing (spike 0640; bugs 0477, 0584, 0594).
  - A `Selection` carries `sourceEmpty: true` when the source it was selected from loaded nothing at all. The kernel's and eess-ts's `select()` set it: a builder whose `sourceEmpty()` says so (eess-md's builders over an empty corpus), and an eess-ts project that loaded no source file. A hand-built selection without it is unchanged.
  - `correspondence()` over such a side reports the empty source, once, as an unsuppressable finding: under the rule when the join examined nothing, as `emitter/source-empty` beside what it did examine. Two loaded sides that select nothing still pass, as an absence join over nothing does.
  - eess-crossvalidate: `diagramMatchesCode`, `adrCitationsResolve` and `embeddedDiagramsMatchCode` over an empty corpus or project report the empty source, once per preset; they passed. `scenarioTestsResolve` and `scenariosCovered` report a project that loaded no source file even under `expectEmpty: true`, and `scenarioExemptionsCurrent` reports it beside the exemptions it counted; all three passed.

  To migrate: a run that turns red here was passing over an input that never loaded. The finding does not yet name which input (bug 0641): check each input the rule or preset takes (the tsconfig's `include`, the corpus roots, the diagram) and fix the one that loaded nothing, not the declaration. A selection you build yourself is unchanged; set `sourceEmpty: true` on it when your loader found nothing.

- e651544: **Breaking (@nielspeter/eess):** an unsuppressable configuration finding, or a configuration error, now fails the three kernel paths that used to let it pass (bugs 0577, 0586, 0595). Each was a false green.
  - A preset under `report: 'warn'` (`finishPreset`) throws every finding that carries `bypassFilters`, as a builder's `.warn()` already did. It used to print such a finding and return, so the run exited 0. Ordinary violations under `warn` are still printed and returned. Every preset in the family ends in `finishPreset`, so this reaches every dialect's presets.
  - `collectViolations` rethrows anything a rule's `check()` throws that is not an `ArchRuleError`: an `ArchConfigError` such as an unknown report mode, or a bug in the rule. It used to return no violations for a rule that refused to run. It now recognises an `ArchRuleError` by its structure (`isArchRuleError`), so a second kernel copy's violations are kept instead of dropped.
  - `generateBaseline` still writes the baseline for every finding it can accept, then throws an `ArchRuleError` naming each configuration finding it left out, as `eess-ts baseline` writes, prints and exits 1. It used to leave them out without a word.

  To migrate: a run that turns red here was reporting green over a broken instrument; fix what the finding names. eess-ts's own `collectViolations` and `generateBaseline` are unchanged.

## 0.11.0

### Minor Changes

- a55b355: New on `@nielspeter/eess/internal`: `registerSourceText(root, files)` (ADR-024). A dialect whose files are not on disk claims an absolute root and registers the texts under it; the waiver scan in `applyFilters` then reads a claimed file's `eess-exclude` directives from those texts, never from the disk. The registry is one versioned object on `globalThis`, shared by every kernel copy in the realm.

  For a violating file under a claimed root, the scan reports an unsuppressable finding, never a silent disk read, when the registry cannot be read, the path lies under two roots, the root or the reported path exists on disk, or the texts do not hold the path. Each finding names its cause and remedy and leaves the violation unwaived. A file under no claimed root is read from disk, as before. Registration refuses a relative root, a root on disk, a root that overlaps another, a different map under a claimed root, a non-canonical key and a non-string text.

## 0.10.1

### Patch Changes

- c9990ed: A configuration finding that several rules report, collapsed to one by `eess-ts check` and `checkAll`, no longer says "this one option generated N rules that cannot enforce anything" (bug 0461). That sentence was written for a preset's dead glob and was appended to every collapsed finding: an undeclared box mark reported by three hand-written rules that each enforce read as three dead rules. The note now says only what the collapse knows: "Reported N times in this run under this rule id and subject; listed once." A dead or empty selector's own message still says its rules cannot enforce anything. No rule changes verdict. A caller that matches the old note's text must update its pattern.

## 0.10.0

### Minor Changes

- 4aabc59: The terminal and plain formats print a violation's rule id (bug 0606). `formatViolations` (the terminal output of `reportViolations`, `finishPreset`, `.check()` and `.warn()`, and so of every dialect CLI) prints `Rule: <ruleId> — <description>` when the rule has an id, and `formatViolationsPlain` prefixes `[<ruleId>] ` to the violation's line. The id is the handle an `// eess-exclude` comment and a preset's `overrides` name, and only JSON and GitHub output carried it. A finding whose description is its id (the `emitter/*` findings) prints it once; a rule without an id reads as before. A caller that parses the text output must expect the id. `eess-ts check` prints through this formatter, so its terminal output carries the `Rule:` line too; none of eess-ts's own code changes.

### Patch Changes

- c7dbd2d: A link's autofix rewrites its URL, and is applied once however many rules propose it (bugs 0563 and 0564).
  - eess-md: an inline link's fix span starts where its destination does, after the `](` that closes its text. It used to be the last match of the decoded URL in the link, so a title holding the same text (`[x](./old.md "./old.md")`) got the fix and the URL stayed broken. A destination the source does not write as the parser reads it (an escape, an entity) now gets no fix rather than a guess, and an autolink (`<https://…>`) carries no URL span (`MdLink.urlStart`/`urlEnd` undefined), since no fix rewrites one.
  - eess (kernel): `applyFixes` treats identical fixes (one file, one span, one replacement) as one edit, applied once. Two rules that find one broken link, such as `resolve()` and `beLinkedBack()`, used to cancel each other's fix, so `--fix --apply` skipped both. Fixes that overlap and differ are still all skipped. `ApplyResult.applied` counts distinct edits.
  - eess-ts: `eess-ts check --fix --apply` applies such a fix, and reports it once.

- efd91e5: The zero-examined finding names each cause with its own remedy (bug 0589): a dead selector or an empty project, subjects written in a form the rule does not read (write them in a form it reads), a rule that never reaches its examining seam, and a source that is legitimately empty, which alone is offered `.expectEmpty()`. It used to offer `.expectEmpty()` first, as the one concrete remedy, and declaring it over a corpus of wikilinks turned a link rule green with no link checked. The finding's first sentence, "this rule examined zero units", is unchanged; a caller that matches the message past it must update its pattern. A corpus of wikilinks declared empty still passes until eess-md reports wikilinks (proposal 015).

## 0.9.0

### Minor Changes

- 87f0643: **Breaking:** a `correspondence()` counts as examined only what its checks read (bug 0400). A one-way `beComplete()` counts the side it checks, a `beComplete()` in both directions counts both sides, and `preserveRelations()` counts the left elements it compared. It used to count both sides whatever the direction, so a `left-to-right` check whose left side was empty passed with `.expectNonEmpty()` declared, because the right side's elements counted as evidence; and `.expectEmpty()` on such a check expired when the side it never reads grew. Now `.expectNonEmpty()` reds over an empty checked side, and `.expectEmpty()` holds while that side is empty. Without a declaration, a one-way check over an empty checked side still passes, as an absence assertion satisfied by emptiness, and so does a `preserveRelations()` whose non-empty sides share no key: `.expectNonEmpty()` is the only protection in both. To migrate: a rule that declared `.expectNonEmpty()` on a one-way check may now report its checked side empty, which was always true; a `preserveRelations()` whose sides share no key now examines zero; a `correspondence()` with no check chained now fails, reporting that it examined zero units, where it used to pass over non-empty sides having asserted nothing. eess-ts and eess-md re-export `correspondence()`, so a rule built through either sees the same change; eess-crossvalidate's `adrCitationsResolve`, `diagramMatchesCode` (with a one-way `completeness`) and `embeddedDiagramsMatchCode` are one-way correspondences and count the same way; only `adrCitationsResolve` takes `expectNonEmpty` (the others: bug 0544). eess-mermaid and eess-gherkin are named, at minor, because they depend on the kernel and ship its break to whoever installs them; their own rules do not change.

  `adrCitationsResolve(corpus, project, { expectNonEmpty: true })` (eess-crossvalidate) declares that the ADRs cite at least one test: zero citations is then a finding. Without it, zero citations passes, as before.

  `mergeCollectResults` declares the merged receipt empty when every member that ran declared, and at least one ran: a `notRun` member is absent and is not asked to declare. It used to require every member to declare, so a merge of one rule switched off beside members that all declared empty reported a pass without evidence. A merge whose members all never ran still declares nothing. This is the kernel's rule for every merge, so any eess-ts preset with a rule switched off and every other member declared empty now passes where it used to report a pass without evidence.

### Patch Changes

- 8685289: Examples, comments, test fixtures and the eess-md README's localized-header example use German, and the locale-collation probes use Czech, in place of the language they used before. No behaviour changes; a patch so the published README and the shipped comments carry the change.

## 0.8.0

### Minor Changes

- 94685a7: A dialect can now report why an absence rule (a `notExist()`, or any condition the kernel marks as satisfied by an empty selection) examined nothing: a new protected hook, `cardinalitySelectorFault()`, is asked after an empty source and before `.expectEmpty()`, so a broken selector is red even when declared empty (bug 0460). It is inert by default; eess-md's builders answer it. New on `@nielspeter/eess/internal` for dialect authors: `notExistCondition`, `globTextFault`, `repoRelativeCorrection`, and the types `SelectorFault`, `NotExistOptions`, `TextBase` and `GlobTextFault`. No root export changes; the hook's return type, `SelectorFault`, is on `/internal` only, so a dialect that overrides it imports it from there.

  A condition marked as asserting cardinality (a returned `notExist()`, a `correspondence` side) is now frozen. Assigning to one was never supported: `notExist().evaluate = () => []` kept the empty-selection exemption on a condition that checked nothing (bug 0462).

  eess-ts's `syntacticFault` now reads the kernel's glob-text rules; its signature and results are unchanged.

- 9675402: New (ADR-021, plan 0486): a predicate may declare that it cannot judge a subject, with the optional `Predicate.undecided(element)` returning `Undecided[]` (each a file, a line, an element and a message). `not`/`and`/`or` evaluate it in strong Kleene logic, in the kernel and in eess-ts alike. A rule selects only subjects it can decide, and reports each cause once as a finding no `.excluding()`, `.warn()`, baseline or diff-aware mode removes, wherever the rule's verdict depends on it. `.select()`, `matchingElements` and eess-ts's builders, which hand back no findings, throw an `ArchConfigError` naming the cause instead. `not(p).test` refuses a subject `p` cannot judge. The receipt carries `undecided`, the number of such causes. No existing predicate declares the member, so no existing rule changes. `matchingElements` now takes the door's name from its caller (`/internal`; every caller in the family passes one). New in `@nielspeter/eess/internal`, for dialect authors: `membership`, `partition`, `kleene`, `negatedTest`, `undecidedViolations`, `refuseUndecided`, and the types `Membership` and `Door`. eess-ts and eess-gherkin re-export `Undecided`.
- 27e7542: New on `@nielspeter/eess/internal` for dialect authors: `uniqueByCondition` and its options type `UniqueByOptions` (plan 0459, proposal 017 block 13). It is the one condition behind a dialect's `beUniqueBy`: no two selected elements share a key. Every member of a group is a finding at its own place through the dialect's own violation constructor, naming the others (at most ten, then "and N more"), so excluding one member cannot hide the group. Keys compare exactly; normalising is the caller's. It is not satisfied by an empty selection: zero elements is the kernel's zero-examined finding. No root export changes.

### Patch Changes

- e80aeb8: `beUniqueBy`'s message names the other members of a group in location order, a run of digits compared as a number, instead of in the order the elements loaded (bug 0526). The same duplicates now give the same message on every runtime, and in a group of more than eleven the ten others named are the first by location.
- d6978d3: The `expectNonEmpty()` docstring no longer recommends `.expectNonEmpty()` as a glob-typo guard for a `.notExist()`-shaped rule (bug 0466). On such a rule the declaration can never pass: a selected element fails the condition, and an empty selection fails the declaration. The docstring now says so, and points to a positive rule over the same population as the guard.
- 27e7542: A preset given a `report` mode other than `'throw'`, `'return'` or `'warn'` now throws `ArchConfigError` naming the value (bug 0508). It used to print the violations and pass, so a JavaScript rule file or a mode read from config that misspelt `'throw'` exited 0 over real violations. Omitting `report`, or passing `undefined` or `null`, still means `'throw'`.
  - eess-ts's presets (`recommended`, `agentGuardrails` and the rest) refuse the same way, and their message lists `'builders'` beside the other three, since they take it too.
  - eess-md's presets `honestyAtClose` and `adrEnforcement` finish through `finishPreset`, so a misspelt mode now throws there too (`honestyAtClose(c, { report: 'thorw' })` is this bug's reproduction).
  - eess-crossvalidate's bindings that finish through the kernel's `finishPreset` (`scenarioTestsResolve`, `scenariosCovered`, `scenarioExemptionsCurrent`, `scenarioCitationsResolve`, `tableErAgree`) refuse a misspelt mode the same way.

  TypeScript already rejected these values, so a caller whose rule file type-checks sees no change.

## 0.7.1

### Patch Changes

- a7420c2: The family loads under Bun again

  Fixes [bug 0439](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0439-the-family-fails-to-load-under-bun-from-eess-0-5-1.md).
  From eess 0.5.1 on, importing most entries under Bun failed at link time with
  `SyntaxError: Export named 'registerHooks' not found in module 'node:module'`, including eess-md's
  `corpus()`, which has nothing to do with the CLI: the kernel imported `registerHooks` by name for the
  CLI's resolve hook, and Bun's `node:module` has no such export. The kernel now imports `node:module`
  as a namespace. All 28 published entries and both CLIs load under Bun 1.4.3, and CI checks that on
  every change (plan 0448). This is a load guard, not a claim: no package claims Bun support yet
  (ADR-020), and Node stays every package's runtime.

## 0.7.0

### Minor Changes

- 16a5aec: **Breaking (@nielspeter/eess):** an exclusion comment (`eess-exclude`, `eess-exclude-start` /
  `-end`) is now read only in files the kernel can lex: JavaScript and TypeScript (including Vue and
  Svelte) and Markdown. In any other file, such as `.feature`, `.yml`, `.py`, `.mmd` or `.graphql`, no
  directive is read.

  This fixes a false green (bug 0419). Such files used to be read as if they were JavaScript, so `//`
  text inside a Gherkin doc string or a YAML block scalar, which is data and not a comment, was taken as
  a waiver and suppressed a real finding. Gherkin's own `#` comment was never read either.

  If a build relied on a waiver in one of these files, written with `//` or as `<!-- eess-exclude … -->`, its
  finding now reports again. There is no
  supported waiver syntax for these file types yet. Fix the finding, or narrow the rule's selection.

  Every dialect that reads exclusion comments through the kernel ships this break to its adopters,
  so each takes a minor bump: `@nielspeter/eess-ts` (for findings in files other than code), `@nielspeter/eess-gherkin`
  (findings in `.feature` files, fixed by this), `@nielspeter/eess-mermaid` (`.mmd` files) and
  `@nielspeter/eess-crossvalidate`. `@nielspeter/eess-md` reads only Markdown, which is unaffected; it
  is bumped only because it depends on the kernel.

## 0.6.1

### Patch Changes

- b1335f5: A deferred warning's `accepted` list now holds across checkouts of the same repository, for a builder that names its project (bug 0389). `asSeverity('warn', { accepted })` compared each finding's raw subject. Producer identities carry the absolute path, so a list written on one machine matched nothing on another, and the advice text printed the author's path for adopters to paste.

  The advice now prints a portable form: each path in the subject becomes `<root:NAME>/relative/path`, where the root is the nearest `.git` or workspace marker above the project's tsconfig and NAME is that root's `package.json` `name`. A finding matches an entry by its raw subject or by that form, so a list written before this change still matches in the checkout it was written in.

  No portable form, and so the old behaviour, for a builder that names no project, a repository without a root `package.json` name, or a path written inside prose. A finding whose own subject already contains `<root:` turns portable matching off for its rule: that rule compares raw subjects only, as before. When another finding of the rule is outside the list, the advice names those subjects and the remedy. Two known residuals are stated and tested: two different repositories that share one `package.json` name, checked by one rule file with one list, share an entry for the same relative path (this includes two same-named submodules, or a nested repository with its outer one's name); and an entry kept for a finding that spelled `<root:`, once that finding is fixed, can equal another finding's portable form.

  Kernel: `discoverNamedRepository` and `portableTokens` in `@nielspeter/eess/internal`. `portableSubjectOf` is now the one definition both baseline hashes use. Hash values are unchanged.

## 0.6.0

### Minor Changes

- 22bd95d: A path glob can name segments above the tsconfig root

  **Breaking (@nielspeter/eess, @nielspeter/eess-ts):** a path glob led by `**/` is now
  matched against a third spelling of each path — the path named from your **repository
  root** (the nearest `.git` or workspace marker above the tsconfig) — as well as the
  absolute path and the tsconfig-relative one.

  **Are you affected?** Yes if your checkout path contains a dot-segment
  (`~/.worktrees/…`, a cache directory, some CI workspaces) **and** any rule spells a
  `**/` glob naming a package directory, such as `'**/apps/api/src/**'`.

  **Find out before you upgrade.** Run your gates on the version you have and count the
  selectors reporting "can never match anything in this project". Those are the rules
  that go live. An adopter measured 61 of them in a dot-directory worktree against 0 in
  a plain one — and, worse, one rule that caught a planted import in the plain run and
  **passed** in the dot run.

  **When you upgrade:** run your gates and **read the new findings before you regenerate
  a baseline.** Regenerate first and you bake the vacuous pass in permanently.

  Fixes [bug 0348](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0348-a-glob-naming-segments-above-the-tsconfig-root-still-dies-under-a-dot-directory.md).
  `'**/apps/api/src/**'` — how a monorepo addresses its own packages — selected
  **nothing** under such a checkout, and the rule **passed**. Neither existing spelling
  could express it: the absolute path carries the checkout's dot-segment, which
  picomatch's default `dot: false` will not let `**` cross, and the tsconfig-relative
  path has `apps/api/` stripped off the front — the very segments the glob names.
  eess-ts 0.8.0 shipped
  [0339](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0339-globs-match-nothing-when-the-project-sits-under-a-dot-directory.md)
  as the fix for this symptom and covered only globs written relative to a package root.

  **What changes for you.** Under an ordinary checkout, nothing: the repo-relative path
  is a suffix of the absolute path and `**` crosses any dot-free segment, so the third
  spelling selects nothing the first did not — measured over a fixture rather than
  argued. Under a checkout with a dot-segment above the repository root, globs that
  silently matched nothing now match, so **a rule that was passing vacuously can start
  failing and a baseline can gain entries.** That is the defect being fixed, and it is
  why this is a break rather than a patch.

  A **project-relative** glob (`'src/**'`) is deliberately unchanged: that spelling means
  "relative to the project root", the project root is the tsconfig's directory, and giving
  it a second root would make one glob name two different directories in a monorepo. Only
  the `**/` spelling, which says "anywhere", reaches above the tsconfig.

  The third spelling is only as stable as your repository root. `.git` absent and no
  workspace marker — a Docker build, a `git archive` tarball, some CI source artifacts —
  resolves the package instead, and the spelling collapses onto the tsconfig-relative
  one. It is only ever additive, so nothing breaks; a rule can select differently in CI
  than locally.

  **API, for anyone building on the kernel:** `PathUniverse` gains two **required**
  fields, `repoRelativeFilePaths` and `repoRelativeParentDirs`, and `viewsFor` gains a
  **required** third parameter saying whether the matcher reads them. Both are required
  rather than optional on purpose — a caller that forgets would get the generous union,
  and a view the matcher has and the universe lacks reports a working rule as one that
  "can never match anything in this project". `viewsFor` ships from
  `@nielspeter/eess/internal`, so an external two-argument call no longer typechecks.

  The four sibling dialects are named at `minor` because they re-export the kernel and an
  adopter may install one of them holding no range on `@nielspeter/eess` at all — a break
  announced only where it happened would reach them as an inherited patch, under a
  changelog reading "Updated dependencies". Nothing in their own behaviour changes.

## 0.5.1

### Patch Changes

- bc38ee1: **Fix: a rule file may import a sibling module under `"type": "module"`.**

  TypeScript requires the emitted `.js` specifier for a relative import under
  `nodenext`, and Node performs no `.js` → `.ts` substitution — so the specifier
  `tsc` demands is the one Node cannot resolve. The failure was
  `ERR_MODULE_NOT_FOUND` rather than a `SyntaxError`, which the loader's fallback
  does not recognise, so the error rethrew:

  ```
  Error: rules.ts could not be loaded (Cannot find module '/…/sibling.js'
  imported from /…/rules.ts), so none of it could be diagnosed.
  ```

  `check`, `doctor` and `explain` all failed, and `explain` failed with a raw
  stack. In practice a TypeScript ESM project could use the CLI only while every
  rule fitted in one file with no local imports — the moment rules were split to
  share a `project()` instance, the CLI stopped working.

  The process loader now performs the substitution and the native import is
  retried. Resolution is the only thing that changed; execution is untouched, so
  a rule file still loads into the CLI's own module registry.

  Nothing to change in your rule files. If you split them, this is the release
  that lets the sibling line resolve: a relative `import { p } from './sibling.js'`
  in `arch.rules.ts`, alongside the package imports it already had.

  ```ts
  import { classes, project } from '@nielspeter/eess-ts'
  ```

  That relative specifier names a file in your tree, not an export of ours, so it
  is written here as prose rather than as a checked fence — this repo has no way
  to resolve it. The gap that makes that necessary is bug 0280.

  Two related repairs ship with it. `doctor` no longer suggests a test runner as
  the cause for a file that imports none — the sentence misled the reporter of
  this bug into concluding, in writing, that `doctor` refuses any file importing
  vitest. And `eess-mermaid`'s config loader carried the same shape and takes the
  same fix.

## 0.5.0

### Minor Changes

- 48bf698: **Breaking (@nielspeter/eess):** an empty source can no longer be declared away, and it gets its own finding

  ADR-014 §4 states the precedence: "an empty source (`sourceEmpty`) outranks any declaration and names
  the source." The evidence gate honoured `declaredEmpty` before it ever read `sourceEmpty`, so a
  hand-assembled receipt could set both and pass. Measured before this change:

  ```js
  finishPreset(collectResult([], { examined: 0, sourceEmpty: true, declaredEmpty: true }))
  // -> green
  ```

  That is a verdict declaring away a source that loaded nothing — the escape hatch the comment beside
  that branch claimed this ADR had closed. It now reds, and so does the same receipt with `notRun`.

  **New finding id: `emitter/source-empty`.** An empty source previously produced the generic
  `emitter/pass-without-evidence`, whose remedy is "widen the selection, or declare it" — both wrong
  here, because no declaration can make an absent source into evidence. The new finding names the
  source and says so: fix the project, the tsconfig, or the glob. If you match on `ruleId`, this case
  moves from `emitter/pass-without-evidence` to `emitter/source-empty`.

  **The zero-examined message no longer names a preset's option.** It said `expectEmpty: true in a
preset's report options`, which ADR-014 §4 forbids at a seam that is frequently not a preset — the
  same defect that made `checkAll([])`'s remedy unreachable. It now names what a hand-assembled receipt
  can actually do: `collectResult(violations, { examined, declaredEmpty: true })`, or `.expectEmpty()`
  on a builder.

  **Every dialect is named at `minor` because every dialect ships this break.** They depend on the
  kernel, so an adopter installing one of them takes the new precedence without asking — and
  changesets propagates a dependency bump as a patch regardless, which is the release a `^0.x` range
  accepts silently (bug 0185's shape).

  **Both seams, not just one.** `mergeCollectResults` exempted a `sourceEmpty` member from its
  dead-member filter — correct for "did this member say why it contributed nothing", wrong once §4
  makes that answer a fault. Fixing only the gate left the two doors disagreeing about one receipt:
  `finishPreset` reddened it while `mergeCollectResults([thatMember, aHealthyOne])` stayed green. The
  merge names an empty-source member now.

  **`sourceEmpty` can now be contradicted, like every other flag that quiets a zero.** A source that
  loaded nothing cannot have yielded units to examine, so `{ examined: 900, sourceEmpty: true }` is
  `emitter/contradictory-evidence` — it used to be silent. `notRun` and `declaredEmpty` beside evidence
  already reddened; this was the one flag in the vocabulary with no falsifier.

  **The contradiction names the flag it contradicts.** `emitter/contradictory-evidence` hardcoded
  `notRun` in its message, so a contradicted `sourceEmpty` told you to "drop the notRun flag" — one you
  never set. It names the actual flag now, with the matching remedy.

  **Not affected:** every builder-produced verdict. A terminal that loaded nothing already carried its
  own source finding and exits before this gate. The population this changes is the hand-assembled
  receipt, which is what ADR-014's gate exists for.

- 8934365: Report an exclusion comment that cannot apply, instead of leaving it silently inert

  `.excluding()` patterns have warned about matching zero violations since bug 0044. Comment directives never did, so the two ways one goes inert were both
  silent — the author saw the violation their sanction was supposed to cover, and
  nothing else:
  - **The chain declares no rule id.** A comment matches a violation by rule id, so
    `pointers(c).that().areLive().should().resolve().check()` — no `.rule()` — can
    never match one. Worse, the whole exclusion scan was gated on having an id, so
    the file was not even parsed. Found by an adopter review whose own docs had
    just recommended this exact sanction.
  - **The directive is out of reach.** A single-line directive covers the _next_
    line, so one that is not immediately above the finding covers nothing. (What
    "the next line" means where a single physical line holds several logical ones —
    a markdown table row, say — is documented per dialect; the diagnostic itself
    stays domain-neutral, because the kernel emits it for every dialect.)

  Both now print a stderr diagnostic naming the file and line. Neither is a
  finding: the violation is already firing, so the build is red and the author is
  looking at it.

  The two are **not** symmetric, and the difference matters. The out-of-reach case
  knows the directive is this rule's — it matches on id — so it can name the
  region primitive as the fix. The no-id case cannot: a directive in the file may
  belong to another, working rule, and from inside one rule's run there is no way
  to tell. So it states the fact and leaves the id to you, rather than prescribing
  one that might already be claimed.

  **No behaviour changes for a directive that works.** Nothing new is suppressed or
  un-suppressed, and no exit code moves. The one visible change beyond the
  diagnostics is that a rule with no id now parses exclusion comments in files that
  already failed — bounded the same way it always was, and the reason it can report
  this at all.

  A directive in a file with no violations is still never read, so a defensive
  region over clean code costs nothing and is not reported.

  **`@nielspeter/eess-ts` gets the same change, and that is not incidental.**
  It carries its own copy of `applyFilters` (`packages/ts/src/core/execute-rule.ts`
  — an independent fork, tracked by plan 0188), so a fix landing only in the kernel
  would have reached `eess-md`, `eess-mermaid` and `eess-gherkin` while leaving the
  dialect most people install exactly as silent as before. Review caught the first
  version doing precisely that, with a changeset that said "eess now prints…" —
  and found an `eess-ts` test still certifying the old behaviour.

  Both diagnostics now exist in both copies, **print identical text**, and a gate
  holds them to it: `engine/applyfilters-parity` runs the same scenarios through
  both and fails on any divergence. That exists because hand-porting failed three
  times on this one bug — the copy was missed, then its wording drifted once
  ported, then its coverage was never written. Each half has its own test on each
  side now, too.

  `orphanExclusions`'s docstring is corrected alongside: it documented this gap as
  one it could not close and priced it at "a parse per file per rule". The fix came
  in under that estimate, leaving the docstring claiming a gap that no longer
  exists. It now says what that module still uniquely covers — a directive in a
  file that produced no violation, which the enforcement path never reads.

- abc5957: **Fixed: `not()`, `and()` and `or()` were dropping the glob declarations of the
  predicates they compose.**

  The dead-glob diagnosis reads `Predicate.globs` to tell an author that a
  selector like `resideInFolder('scr/**')` matched nothing. The kernel's
  combinators built a new predicate without that field, so composing any
  predicate with them made its declaration invisible — and a diagnosis that
  reports nothing reads exactly like a healthy rule.

  `eess-ts` had fixed this on its own copy of `combinators.ts`; the kernel never
  adopted it. So `eess-md`, `eess-mermaid`, `eess-gherkin` and
  `eess-crossvalidate` all lost the declaration on any composed selector, and a
  mistyped glob under `or(...)` in a markdown rule was silently undiagnosable.
  `negateGlobs` and `combineGlobs` were already the kernel's own, exported from
  `/internal` for `eess-ts` to use — only these three call sites were missing.

  The operator is the load-bearing part, not the presence of a field: a
  conjunction selects nothing as soon as ONE input does (`all`), a disjunction
  only when EVERY input does (`any`), and `not` inverts the operator as well as
  each leaf's polarity — a negated site over-selects rather than going vacuous,
  but a `not` nested inside the subtree flips it back.

  Consequence for adopters: a composed selector whose glob is dead can now
  produce a configuration finding where it previously produced silence. That is
  the diagnosis working, not a new rule — but a rule file with a typo that was
  quietly passing will now say so.

- e82c27d: eess now runs its own `agentGuardrails` preset against its own source
  (`check:guardrails`, in the validate chain and in CI). It used to dogfood only
  `recommended`; the preset written for "the mistakes AI coding agents make most
  often" was the one exempted, in a repo written by AI coding agents.

  The exemption lived as a comment claiming the rules fired on legitimate style —
  "18 `throw new Error`, 270 by-design-similar rule-wrapper bodies". That rationale
  was self-sealing: it was the reason not to run the preset, so nothing ever tested
  it. Run, it reported 84 copy-paste findings rather than 270 — most of them true
  duplicates — and all 17 bare `Error`s were a real finding.

  **New: `ArchConfigError` and `isArchConfigError` on `@nielspeter/eess`** (re-exported
  from `@nielspeter/eess-ts`). Thrown when a RULE is misconfigured — bad arguments to
  a condition, a malformed rule file — as distinct from `ArchRuleError`, which means
  the architecture under test is wrong. It carries `subject`, naming what was
  misconfigured.

  This is not cosmetic. `rule-file-findings.ts` already branched on
  `isArchRuleError(error)` and routed everything else down one generic "rule file
  failed" path, so a rule author who mistyped an argument saw the same surface as an
  unhandled crash. The 17 sites that threw a bare `Error` — argument validation in
  `conditions/`, rule-file loading in `cli/load-rules.ts`, project resolution,
  GraphQL schema loading — now throw `ArchConfigError`. `ErrorOptions` is forwarded,
  so the `cause` chain that distinguishes "graphql is missing" from "graphql failed
  to load" is preserved.

  The preset asked for this type and the repo did not have it. That is what
  dogfooding is for.

  Remaining honestly: `no-copy-paste` warnings, down from 84 at the moment the
  preset was first run to 38 as this ships. Every reduction is an extraction, not a
  threshold move — the shared owner each one produced is named in its own commit,
  and several turned out to be fixes rather than tidying, because the duplicate
  copies had already drifted apart. What is left divides into findings whose
  remedy is a DSL decision (a `haveX`/`notHaveX` pair is duplicated by
  construction, and collapsing it changes the public API) and a handful the
  detector reports on eight or more varying axes, which is same-shape rather than
  copy-paste. Plan 0188 owns the remainder. The gate blocks on errors and prints
  the warnings; it does not call them clean.

- 95bedfb: **Fixed: `--changed` hid the duplicate you had just created.**

  A duplicate-body finding concerns two or more files and carries one `file`, which
  is where it is reported. `diffAware()` keeps a violation when that one path is in
  the changed set — so if you pasted a body into a second file, the finding sat on
  the file you had _not_ touched and was filtered away. Which file that was came
  down to source walk order, i.e. to how the OS enumerated a directory.

  This was true for a plain two-body duplicate, which is the common case, and the
  pair-to-cluster collapse widened it: a family of three reported at one file
  instead of two.

  **New on `ArchViolation`: `relatedFiles?: readonly string[]`** — the other files
  one finding concerns. Optional and additive: a single-file finding omits it,
  existing producers keep compiling, and a consumer that ignores it behaves exactly
  as before. `diffAware()` now keeps a violation when its own file _or_ any related
  file changed. `smells.duplicateBodies()` populates it for pairs and clusters.

  Output volume is unchanged — a finding that names three files is still one
  finding, not three. The alternative considered was emitting the finding once per
  member file, which fixes the filter and gives back part of the 11.7x reduction
  the cluster collapse exists for.

  If you consume violations and filter them by file yourself, read `relatedFiles`
  too, or you will reproduce this bug in your own tooling.

- 725281f: **Breaking** — the kernel splits into two entry points. Family plumbing moves from
  `@nielspeter/eess` to `@nielspeter/eess/internal` (ADR-011).

  `@nielspeter/eess` had never declared what its public API was. It was implied — the
  union of whatever the five dialects happened to import — so nothing could check the
  boundary, and 78 engine internals sat on the published surface: `shallowClone`,
  `isRecord`, `resetEdgeCoverage`, the glob-tree vocabulary, the suppression and
  edge-coverage counters. Because `check:family` required each dialect to re-export
  every kernel symbol its own source imports, each of those was published again by
  every dialect that touched it.

  **What moved.** 71 symbols now live at `@nielspeter/eess/internal`. If you import one
  from `@nielspeter/eess`, change the specifier — nothing was deleted or renamed.

  If you consume a DIALECT and hit one of these, note that `@nielspeter/eess/internal`
  resolves for you only if the kernel is hoisted to your `node_modules` root. Under
  pnpm's isolated layout or Yarn PnP it will not: add `@nielspeter/eess` to your own
  dependencies. That is a direct dependency the family otherwise does not ask of you,
  and it is the honest cost of reaching plumbing.

  **What did not move**, because "unreferenced in this repo" is not "not API":
  `correspondence` and `CorrespondenceBuilder` (documented on six pages, and the public
  surface of eess-md and eess-crossvalidate), `reportViolations` and `finishPreset`
  (named seams in ADR-008), and the `ArchJson*` types, which describe the `--format
json` output that `docs/agent-integration.md` teaches.

  Also still on the root, and worth naming because an earlier draft of this changeset
  said otherwise: `globNode` and `globAnyOf` (the constructors a user-written
  `definePredicate` needs to declare its globs — a documented extension point), and
  `CorrespondenceOptions`, `RelationSpec` and `KeyBy` (the parameter types of
  `correspondence()` and `preserveRelations()`, both public). **Do not rewrite imports
  of those five to `/internal`** — they are not there.

  **The dialects' surfaces shrink too.** A dialect no longer re-exports kernel plumbing
  it only uses internally, so `eess-ts`, `eess-md` and `eess-mermaid` each drop what they
  used to forward. For those, the rule above applies — the symbol is a KERNEL symbol and
  `@nielspeter/eess/internal` has it.

  **That rule does not cover the 37 dialect-local symbols removed in the same release.**
  Those were never kernel symbols, so `/internal` does not have them and there is no
  replacement path; see the companion changeset for the list and the reasoning.

  Measured at release: the kernel root goes 156 → 86 exports, with 673 scanned across
  the family's published entry points. All 86 root exports are documented; 116
  dialect-side exports are still undocumented and are reported rather than gated — ADR-011 clause 1
  covers the kernel root, and no ruling covers the dialects yet (bug 0220).

  `@nielspeter/eess/internal` is a published, versioned contract — breaking it still
  needs a changeset. What it is not is API: nothing there is taught by `docs/` or a
  README, and a consumer writing rules never names it. That boundary is enforced inside
  this repo and is convention outside it, which ADR-011's Enforcement table records as
  `manual` rather than claiming otherwise.

  **Also in this release, and narrower than it sounds:** `@nielspeter/eess-crossvalidate`
  raises its peer floors on the four dialects from `>=0.1.1` to the versions current at
  release. `>=0.1.1` admitted any dialect ever published, which since the kernel split can
  resolve **two copies of `@nielspeter/eess`** — and the kernel holds module-level state
  (coverage counters, suppression counters, identity collisions, the cache registry), so
  that state splits silently. If you pin an older dialect alongside crossvalidate you will
  now get an `ERESOLVE` instead, which is the point.

- 39517a3: One path-suffix resolver, shared by the dialects that had written it twice

  `eess-md` resolved `path:line` code pointers against the repo's file index;
  `eess-crossvalidate` resolved `.feature` citations against a feature set. Same
  algorithm, same three-way answer (exact / unique suffix / ambiguous), same
  exact-wins precedence — and, after the ambiguity work in bug 0254, the same
  "cite a longer suffix" remedy. Two implementations of one idea.

  `pathSuffixIndex` now lives in the kernel behind `@nielspeter/eess/internal`, and
  both dialects call it. It is pure string work over a list of paths — no
  `ArchProject`, no ts-morph — which is the same argument `PathUniverse` already
  makes for living there.

  **No behaviour changes.** Both dialects' existing tests pass unchanged (119 and
  89, none edited — no test file under either package is in the diff), and the
  messages were already identical. Confirmed independently by differential fuzzing
  old against new over 20,000 generated citations. `eess-crossvalidate`'s
  internal `resolveFeature` is deleted; it was not reachable through the package's
  `exports` map, so nothing an adopter could import has moved.

  One small improvement rode along: `resolveFeature` rebuilt its path list on every
  citation, and the index is built once per binding.

  `@nielspeter/eess` takes a `minor` because `/internal` is a published subpath and
  this adds an export to it. The dialects take a `patch` — they lost private code
  and gained nothing an adopter can observe.

- 4fa5e84: **Breaking (@nielspeter/eess):** every builder's `violations()` returns a
  receipt, and the emitters take one.

  [ADR-014](https://github.com/nielspeter/eess/blob/main/adr/014-the-emitter-refuses-a-verdict-without-evidence.md):
  evidence is required at every seam where a verdict leaves eess, not only at the
  terminal. `CollectResult` is now an `ArchViolation[]` carrying `examined`,
  `sourceEmpty` and `declaredEmpty` as own properties. `finishPreset`,
  `reportViolations` and `throwIfViolations` accept and return it.

  **Why this break exists.** A consuming project shipped four corpus gates as
  hand-rolled loops, importing eess's types and its printer and never a
  `RuleBuilder`. Three went inert in one week — a `continue` on a malformed row, a
  counter that fell from 38 compared against 0, a header count compared against
  nothing. Each printed green. The agent that wrote them had been told to use eess
  properly and had a working rule file in the same directory, so neither
  documentation nor example reached it. The seam had to refuse.

  **What breaks for you.**
  - `.violations()` returns `CollectResult`, not `ArchViolation[]`. It is still an
    array — `.length`, iteration, `map`, `filter` and `for…of` are unchanged — so
    most call sites keep compiling. Across this whole workspace the retype produced
    **15 type errors**, which is the measured size of the migration.
  - **`expect(x.violations()).toEqual([])` now fails.** A deep-equal against a bare
    `[]` compares the receipt's own properties too. Use `toHaveLength(0)`, or
    `expect(v.map((x) => x.ruleId)).toEqual([])` to keep asserting identity.
  - A custom builder's `collectViolations()` must return `collectResult(violations,
{ examined })` instead of an object literal. You get one compile error naming
    the member.
  - Handing an emitter a bare array is now a type error, and at runtime a
    configuration finding — `emitter/no-receipt`.

  **Three new unsuppressable rule ids**, the kernel's first hardcoded ones:
  `emitter/no-receipt` (no evidence at all), `emitter/pass-without-evidence` (zero
  examined, zero violations, no declaration) and `emitter/expired-declaration`
  (declared empty, then examined something).

  **A preset that examines nothing now says so**, which is the point and the part
  most likely to redden an existing build. If your corpus legitimately has none of
  a preset's subject — no ER diagrams, no exemptions — declare it with
  `expectEmpty: true`, now on `PresetReportOptions` and therefore on every preset
  in the family. The declaration **expires**: the day the subject appears, it reds
  with `emitter/expired-declaration`. That expiry is what makes it a declaration
  rather than a mute button, and it is why `overrides: { id: 'off' }` is not
  accepted as one — an instruction eess would have to read intent into, and a claim
  nothing can contradict.

  `--format json`'s `summary` gains `examined` (`null` when the caller supplied no
  evidence), because `JSON.stringify` drops an array's own properties.

  The five dialects are named because the break is the kernel's and their
  changelogs should say what changed rather than "Updated dependencies"
  (bug 0185). The four with a barrel — `eess-ts`, `eess-mermaid`, `eess-md` and
  `eess-gherkin` — also re-export the receipt seam, so a standalone consumer of one
  of them never needs a second kernel install to build, merge, report or finish
  one. `eess-crossvalidate` is the exception: it ships flat entry files rather than
  a barrel, and each carries only what its own bindings use, so reaching the
  constructors from there may still need the kernel directly.

- 4fa5e84: **Breaking (@nielspeter/eess):** `presetConstructsNothingViolation` is removed
  from `@nielspeter/eess/internal`.

  It had **no call site anywhere**: not in any of the five dialects, not in this
  repo's scripts, not in a test. Measured before removal — the only occurrence of
  `presetConstructsNothingViolation(` in the workspace was its own definition. It
  was a constructor for a finding nothing constructed, which is
  [bug 0190](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0190-the-preset-constructs-nothing-finding-cannot-fire.md):
  an id with no producer reads as coverage while certifying nothing.

  **Deleted rather than wired**, and that is the decision worth naming. The obvious
  fix was to give it a caller. It was rejected because the finding it produces
  names `(presetName, optionsHint)` — dialect vocabulary the kernel emitter cannot
  know — and because
  [ADR-014](https://github.com/nielspeter/eess/blob/main/adr/014-the-emitter-refuses-a-verdict-without-evidence.md)
  makes the emitter refuse an evidence-free verdict directly, which reaches every
  hand-assembler rather than only the presets someone remembered to guard. A
  finding with an id and no producer is bug 0190's shape with a label on it.

  The preset-shaped diagnosis it was meant to carry already exists dialect-side and
  is unchanged: `eess-ts`'s `assertEnabled` builds it with its own `ruleId`,
  `bypassFilters` and remedy.

  **Nothing that ran before stops running.** `dispatchRule`, `validateOverrides`,
  `throwIfViolations` and `finishPreset` are untouched, and the `'off'` /
  `'warn'` / `bypassFilters` precedence in `dispatchRule` is unchanged — the test
  pinning it still passes.

  The five dialects are named because they depend on the kernel and this is a
  removed export, so their changelogs should say what changed rather than
  "Updated dependencies" (bug 0185). None of them imported it; none needs a source
  change.

  **New (@nielspeter/eess, @nielspeter/eess-ts):** `EMITTER_CONTRADICTORY_EVIDENCE`
  (`emitter/contradictory-evidence`) joins the three emitter rule ids on both roots.

  It fires when a receipt marked `notRun: true` carries a non-zero `examined` or a
  violation — a rule that never ran can have neither. `notRun` is the flag that
  exempts a member from `mergeCollectResults`'s dead-member filter, so without this
  it was the one thing in the evidence vocabulary that could quiet a zero and could
  not be contradicted. `declaredEmpty` always had its expiry; this is the same
  property for the third state.

  Additive: nothing that was green goes red unless it was already claiming both
  that a rule did not run and that it examined something.

- 99a00d4: **Breaking (@nielspeter/eess, @nielspeter/eess-ts): `throwIfViolations` is removed from the public surface.**

  It is gone from three barrels: the kernel root (`@nielspeter/eess`), the
  `eess-ts` root, and the `@nielspeter/eess-ts/presets` subpath.

  **What to do instead.** The call was a one-line alias for `finishPreset` in its
  default mode, and always had been. Replace

  ```ts
  throwIfViolations(violations)
  ```

  with

  ```ts
  import { finishPreset } from '@nielspeter/eess-ts/presets'

  finishPreset(violations, { report: 'throw' })
  ```

  It is on all three barrels, so the import line does not move wherever you took
  the old one from:

  ```ts
  import { finishPreset } from '@nielspeter/eess'
  import { finishPreset as fromTsRoot } from '@nielspeter/eess-ts'
  import { finishPreset as fromPresets } from '@nielspeter/eess-ts/presets'
  ```

  Behaviour is identical — emit to stderr, then throw one aggregated
  `ArchRuleError`. Taking the option explicitly is the point: you can choose
  `report: 'return'` or `'warn'` at the same seam, which the alias hid.

  On `@nielspeter/eess-ts/presets` that became true in this release: the alias was
  published on that subpath and its replacement never was, so `finishPreset` is
  added there now. If you import from `/presets`, you need this version or later
  for the migration to resolve.

  **Why an alias was worth removing.** Not because it was unsafe — your current
  call is type-correct and always has been. It goes because it was a second name
  for one door, and the name hard-coded a choice that belongs to you: whether a
  preset throws, returns its violations, or warns. `finishPreset` makes that an
  argument you pass rather than a decision baked into which function you call.

  The four dialects take a **minor**, not a patch. They do not use the symbol, but
  they depend on the kernel, so this break reaches an adopter through whichever
  dialect they installed. A patch would not be enough: changesets propagates an
  inherited bump as a patch whatever the config says, and a patch is the release
  your caret range takes without asking, under a changelog reading "Updated
  dependencies". Naming them at minor is the only way you get told.

### Patch Changes

- 3a68b5c: **Breaking (@nielspeter/eess-ts):** `eess-ts check`, `eess-ts check --fix`, `eess-ts baseline` and `checkAll()` now fail on a builder that hands back a bare array instead of a receipt — a behavioural break, not a signature one

  ADR-014 requires every emitter to refuse a verdict it has no evidence for. Four doors in this
  package did not: `runCheck` and `runBaseline` built their reports by pushing
  `attributeToRuleFile(builder.violations(), …)` into a plain array, and `runFix` and `checkAll`
  aggregated with `flatMap`. All four drop the `examined` count that `violations()` returns, so none
  reached the evidence gate.

  Measured before this change, over a rule file containing `export default [{ violations: () => [] }]`:
  `eess-ts check` reported `"total": 0`, `"examined": null`, **exit 0**; `eess-ts baseline` wrote a
  baseline file and exited 0; `eess-ts check --fix` exited 0; and `checkAll()` returned silently.

  The three CLI doors now run the gate **per builder**, where the rule file is known, so the finding
  names the file it came from — and three dead builders in one file are three findings, not one.

  **`--fix` refuses before it writes, per builder.** A fix is an edit derived from a verdict, so a
  refused verdict refuses the edits computed from it. Measured before this change,
  `eess-ts check --fix --apply` over an evidence-free builder **rewrote the target file** while the
  same run reported the finding and exited 1. It now reports that builder and applies nothing from it
  — and still applies the fixes from every other builder, which were each verified. The refusal is
  scoped to the emitter's own findings: a dead selector or a stale exclusion says the rule matched
  nothing, not that its verdict is unreadable, and refusing on those made `--fix` a no-op in any
  project with one mis-globbed preset option.

  **`eess-ts check --fix` and `eess-ts baseline` now fail on a rule file that contributes no rules**,
  which `eess-ts check` has always done. A file that loads cleanly and exports `[]` enforces nothing;
  measured before this change, both commands exited 0 over exactly that, and `baseline` wrote a
  baseline from it.

  **A rule you turned off no longer reds a per-builder door.** `mergeCollectResults` has always exempted
  a `notRun` member from its dead-member filter — that exemption is what `notRun` is for — and the
  evidence gate had no matching branch. Measured: `checkAll([healthy, off])` was green while
  `eess-ts check` over the same two builders reported `1 of 2 rules failing`. The gate now exempts it
  too. It is still falsifiable: a `notRun` beside a non-zero `examined` or any violation remains
  `emitter/contradictory-evidence`, and a run where _every_ rule is off still reds, because the merged
  receipt carries no `notRun`. `checkAll` merges its builders' receipts with `mergeCollectResults`
  (fail-closed per member, so one dead builder among many is named rather than absorbed) and consults
  the same gate. A builder with no receipt is `emitter/no-receipt`; one that ran and examined nothing,
  with no declaration, is `emitter/pass-without-evidence`. Both findings are unsuppressable and set the
  exit code.

  **`eess-ts baseline` refuses rather than accepting.** A baseline is a persisted verdict, so a
  builder that certified nothing must not contribute to one. The command still writes the entries it
  _could_ accept, prints the refused finding with its rule file, and exits 1 — the behaviour it
  already had for other unsuppressable findings.

  **`checkAll([])` now throws**, with a message written for that door: guard the array —
  `if (rules.length > 0) checkAll(rules)` — or pass the rules you meant to check. There is no
  declaration form at this door, and the finding no longer offers one: a preset that legitimately
  produces no rules declares that where it is built, not here.

  **`eess-ts doctor` is unchanged, and that is a gap rather than a decision.** A diagnostic returns no
  verdict, so it is outside this clause. But measured against this same probe it prints `No rules that
cannot enforce anything.` and exits 0 — the command whose stated job is reporting rules that cannot
  enforce anything. That is bug 0268 — filed, not excused. A sibling dialect's door is bug 0269.

  **One door stays open, stated rather than implied:** the exported `collectViolations` helper is
  typed to accept a bare array and documented as not throwing, so calling it with `generateBaseline`
  by hand still bypasses the gate. Closing that is a public-API decision rather than a wiring one, and
  it is not made here.

  **The kernel's `dedupeConfigFindings` no longer collapses emitter findings.** It keys on `(rule file,
rule id, offending glob)`, and an emitter finding carries `element: ruleId` and `file: ''` — it points
  at a verdict, not at a place in code — so every occurrence in a run shared one key and merged, with a
  note claiming they were "one edit". Three hand-rolled builders are three edits in three places.
  `keyFor` now returns no key for the four ids in `emitter-findings.ts`.

  **`emitter/no-receipt` now names the call that fixes it.** The message was written for someone calling
  `finishPreset([])` directly; it is now also what a rule-file author meets, and their builder _is_ the
  thing returning the array — so "hand the emitter a builder's `violations()`" described what they had
  already done. It now says `collectResult(violations, { examined })`, and `mergeCollectResults([...])`
  for the combining case. Everything else is unchanged:
  preset fan-out still collapses, and so does a rule with a real narrowing and no glob to name.

  **What breaks.** A rule file or test that hands any of these doors a hand-rolled builder — an object with
  a `violations()` that returns a plain array — used to pass and now fails. That is the point: it was
  certifying nothing. **What to do:** return `collectResult(violations, { examined })` from your
  builder (`import { collectResult } from '@nielspeter/eess-ts'` — no second install), or declare a legitimately empty result with `declaredEmpty: true`. A builder produced by
  this package's own fluent API already carries its receipt and is unaffected; every rule file in this
  repository passes unchanged.

- 725281f: Every package removes `dist/` before it builds.

  `tsc -p` overwrites; it never deletes. A source file that is deleted or moved left
  its `.js` and `.d.ts` behind forever, and `dist/` is gitignored, so nothing showed
  it. Measured before the fix: **36 orphaned `.d.ts`** across the workspace — 34 in
  `eess-ts` — the oldest from plan 0165's engine copy, whose `src/` counterparts no
  longer exist.

  That is shipped output, not a local artifact: `dist/` is what a consumer installs.
  It also silently corrupts any measurement that reads the emitted types — a survey
  of the dialects' public type surface was run against `dist/` during this work and
  answered from files whose source had been deleted.

  `check:integrity` now requires every package that builds to clean first. It checks
  the mechanism rather than scanning for stale files: after this change there are
  never any, and a check that cannot fail is worth less than no check (ADR-009). What
  can still regress is a package added later with no `prebuild`, and that is what it
  catches.

- 725281f: An `// eess-exclude` directive is only read where a comment can actually appear.

  The parser scanned raw source line by line, so text that merely looked like a
  directive — inside a string, a template literal, or a block comment describing
  the grammar — was parsed as a real waiver and **silently suppressed a genuine
  finding on the next line**. A suppression nobody wrote is the worst direction a
  suppression system can fail in.

  Strings, templates, regex literals and block comments are now blanked before
  directives are read (length- and line-preserving, so reported positions are
  unchanged), a directive must open the line's first `//` comment, and the
  HTML-comment forms apply only to non-code files. Measured: the parser read its
  own documentation as 12 waivers; it now reads 0. Real directives are unaffected —
  this repo's own 20 live waivers still apply.

  A directive must also **state a reason**, and block directives **nest**. A
  reason-free `// eess-exclude <rule-id>` used to suppress with only a line on
  stderr — a working kill switch for any rule, on any line, that did not fail the
  build. It now reports instead of suppressing. And `-end` closed _every_ open
  block, so an inner one silently ended the outer; blocks are a stack and `-end`
  pops the innermost. Nesting was previously refused outright rather than
  supported.

  Audited this repo's own 25 files carrying directives: 24 exclusions, 0 warnings —
  every waiver already stated a reason, so nothing here changed behaviour.

- 3c58845: Name an id-less rule by its `.because()` reason in the "declares no id" diagnostic

  A rule with no `.rule({ id })` cannot honour an exclusion comment, and eess says
  so. But an id-less rule has no id to name, so several such chains over one file
  printed byte-identical lines — three chains, three identical warnings, and no way
  to tell which one needed the id without re-reading the rule file and counting.

  Every rule already knows how to describe itself — `describeRule()` is on the
  builder that constructs the filter context — so the message names it by its own
  sentence, with no author action required:

  ```
  [eess] This rule ("that extend Base should not import Legacy") declares no id,
  so no exclusion comment can apply to it — …
  ```

  If a builder has no sentence to give (its `describeRule()` reports `unnamed`), a
  `.because()` reason is used instead; `.because()` works without `.rule({ id })`.
  A rule with neither is genuinely anonymous, and its message is unchanged. Whitespace in the reason is collapsed, because the reason is prose and
  may wrap while this report is deliberately one line per file.

  Diagnostic text only — nothing is suppressed differently and no exit code moves.
  Both copies of `applyFilters` changed together, which
  `engine/applyfilters-parity` checks: landing it in the kernel alone makes the
  copies diverge and fails the build.

## 0.4.0

> **Upgrading from 0.2.2? Read the 0.3.0 section below as well.**
> 0.3.0 was versioned but **never published to npm** — the last release
> of this package was 0.2.2, so this release carries two minors' worth of
> changes. A `## 0.3.0` heading normally means "a version you already
> have"; here it does not, and some of the changes that will affect your
> build are in it.

### Minor Changes

- 7031427: A rule that selects subjects and asserts nothing about them now fails — bug 0155.

  **Breaking (0.x — minor signals it, not a 1.0 stability claim):** a rule
  written as `.that().<predicate>.should()` with no condition after it used to
  pass in **total silence**. It now produces an unsuppressable configuration
  finding, so a build that was green on such a rule will go red on upgrade with
  no code change of its own.

  That is the fix working. Such a rule cannot fail, so it certifies nothing while
  reading as coverage — the false-green class ADR-009 and ADR-010 exist to make
  unrepresentable.
  - **The guard was unreachable, not merely quiet.** It tested
    `_conditions.length === 0 && _phase === 'predicate'`, and `should()` sets the
    phase to `'condition'` — so for every rule shape the DSL documents it could
    never fire. Even the stderr warning it was routed to never appeared. The
    `_phase` term is gone.
  - **A finding, not a warning**, per ADR-009 rule 1's discriminator: the remedy
    is not optional. There is no state in which "keeps asserting nothing" is
    correct — add a condition, or delete the rule. (`no-silent-catch` and
    `no-empty-bodies` stay `warn` precisely because they carry suppressible false
    positives a reader must judge one by one. This carries none.)
  - **`bypassFilters`**: `error` regardless of `.asSeverity('warn')`, refused by
    `.excluding()`, skipped by diff and baseline. It reports that the rule's own
    instrument is broken, not a fault in what was examined.
  - **A dead selector still reports as a dead selector.** This finding fires only
    when subjects were actually selected; a rule with a dead glob and no
    condition reports the dead glob, the more useful root cause.
  - **Every builder gives the same answer.** `slices()`, `schema()`,
    `schemaFromSDL()` and `resolvers()` carried the identical branch as a stderr
    warning and now fail too, each with its own remedy. Fixing only the kernel
    would have left one DSL with four different answers to the same mistake.

  **Every dialect is named deliberately.** The behaviour change is in the kernel,
  but an adopter installs `eess-ts` (or `-md`, `-mermaid`, …) and reads _that_
  package's changelog. Declaring only the kernel would route this text to a
  package they may not know exists, while their own changelog said "Updated
  dependencies" — the standalone-sufficiency failure `check:family` exists to
  prevent, in documentation rather than code.

  **Migration:** each finding names the rule and both remedies. Add the condition
  you meant to assert, or delete the rule. If a rule was deliberately held as a
  reusable _selection_, keep holding it — the finding fires only when a rule is
  actually executed, not when a selection is derived from.

  Measured before landing: **zero** assertion-less rules across this repo's own
  five gate files, and one affected test — a kernel contract test that was green
  for the wrong reason and is rewritten here to prove its contract directly.

- 7031427: The baseline records what a measurement COUNTS, and refuses to compare across a change of unit — bug 0171.

  **Breaking (@nielspeter/eess-ts)** — 0.x, so a minor signals it, not a 1.0
  stability claim. A baseline that previously suppressed silently can now report on
  upgrade with no code change of its own, which is the same class as the other
  breaks in this release.

  **Why `eess-ts` is named as the owner and the other dialects are not.** The
  mechanism lives in the kernel's baseline, but only `eess-ts` produces findings
  carrying a `measured` value — `eess-md`, `-mermaid`, `-gherkin` and
  `-crossvalidate` produce none, so their adopters have no baselined measurement
  that could stop comparing. Declaring them would announce a change their users
  cannot observe. If a dialect ever gains a metric finding, this reasoning expires
  and it belongs in the list.

  **Read this if you hold a baseline with metric findings.** An accepted ceiling is
  a number in a unit, and until now the baseline compared across a change of unit
  without noticing. `linesOfCode` changing from span lines to code lines (same
  release) moved every baselined size ceiling by roughly 3x while the identity hash
  stayed put — so entries kept matching, kept suppressing, and a class could grow
  to about three times its accepted size with the build green the whole way.

  Violations now carry `measuredUnit`, baseline entries persist it, and a stored
  measurement is compared only when the units demonstrably agree. When they do
  not, the finding is **reported** rather than silently re-accepted, alongside a
  configuration finding naming the affected elements with both numbers and telling
  you to regenerate.

  **What you will see on upgrade:** if you have baselined `maxClassLines`,
  `maxMethodLines` or `maxFunctionLines` findings, they will be reported once,
  with an explanation. That is the point — your ceilings were recorded in span
  lines and this version measures code lines, so the old numbers cannot be
  compared. Check each element is genuinely acceptable at its new number, then
  regenerate. Baselines for `complexity`, `methods`, `parameters`, `properties`
  and `named-exports` are unaffected: those metrics count what they always
  counted, so old entries stay valid.

  Re-accepting without reading re-baselines whatever drift the old unit was hiding.

- 7031427: **Breaking (@nielspeter/eess)** — a second `.should()` no longer discards the
  first assertion (bug 0156, the kernel half). 0.x, so a minor signals it.

  The kernel's `RuleBuilder.fork()` cleared the condition list, so
  `.should().X().should().Y()` silently dropped `X`. A rule that asserted two
  things asserted one, and nothing reported the loss — a false green in the
  engine itself.

  **Read this if you write rules with `eess-md`, `eess-mermaid` or
  `eess-gherkin`.** All three extend the kernel's `RuleBuilder`, so all three
  carried this. On upgrade, a rule spelled with two `.should()` calls starts
  enforcing the assertion it was silently dropping, and **can report violations it
  never reported before**. Those findings were always real; they were being
  discarded. Check each one on its merits rather than re-baselining.

  The dialects are named at `minor` rather than inheriting a `patch` because the
  change is observable in their output (bug 0185).

  **`eess-ts` is named too, and it is the one dialect this does not actually
  change.** It carries its own copy of the builder stack, already fixed, so its
  behaviour is identical before and after. `check:release` required it anyway and
  is right to: the rule reads the dependency graph, and eess-ts really does depend
  on `@nielspeter/eess`, so an adopter of eess-ts would otherwise inherit this
  release as a silent patch. That the declaration over-states what changes _for
  that one package_ is a consequence of the duplication, not of the rule — the
  gate cannot know a dialect quietly stopped using the kernel module it depends
  on. Recorded rather than waived.

  **Why it was one-sided.** `eess-ts` got this fix when plan 0165 copied the
  upstream engine in; the kernel did not, and nothing recorded the split. The
  duplication that allows it is [plan 0188](https://github.com/nielspeter/eess/blob/main/work/plans/0188-unify-the-duplicated-engine-modules.md).

### Patch Changes

- 26f7352: `reportViolations` counts the violations it writes, exposed as
  `violationsEmittedCount()`.

  Purely additive: an internal counter and an accessor, no behaviour change. Nothing
  about when or what `reportViolations` emits is different.

  **Why it exists.** A caller that aggregates reporting — `eess-ts check` — needs to
  know whether anything emitted while it was loading a rule file, so it can tell the
  user their `--baseline` / `--changed` did not apply to output that was printed
  before the CLI saw it.

  The version of that check which shipped first counted the writes it **suppressed**
  and read the absence of a suppression as "nothing was written". That is a double
  negative and it is unsound: a rule file that silences one terminal while leaking
  through another satisfies it _while leaking_. Measured — a `report: 'warn'` preset
  beside a silenced `.check()` in one file leaked 7 violation blocks and the run said
  nothing at all. A silence built on a stale signal is worse than the false claim it
  replaced.

  Counting emissions answers the question directly, at the site that does the
  emitting. `eess-ts` counts its own second emitter the same way and reads the sum.

  The accessor is kernel plumbing rather than a surface to write rules against, so
  `eess-ts` does not re-export it.

## 0.3.0

### Minor Changes

- 928ce4a: Fold ts-archunit's fail-closed engine into the kernel (plan 0088), porting
  its ADR-008/ADR-009 doctrine as eess ADR-009 (Agent-First Failure Surfaces)
  and ADR-010 (A Pass Is Constructed From Evidence).

  **Breaking (0.x — minor signals it, not a 1.0 stability claim):**
  - **A rule that examines zero units now throws by default.** Previously,
    many rule shapes silently passed when a predicate matched nothing, a
    glob resolved to no files, or a project loaded no source at all —
    indistinguishable from "correctly found nothing wrong." That's now an
    unsuppressable configuration finding (`bypassFilters: true` on the
    violation) unless declared intentional with the new `.expectEmpty()`
    chain method. `.excluding()` and inline exclusion comments cannot
    silence it; ordinary `.check({ baseline })`/`.check({ diff })` filtering
    doesn't either.
    **Migration:** if a rule you own legitimately expects an empty corpus
    right now (mid-migration, a folder not yet populated), add
    `.expectEmpty()` to the chain. Everything else needs no change — the
    new throw only fires where the rule's own instrument was already silently
    broken.
  - **A held selection is no longer mutated by chain methods.**
    `.that()`/`.excluding()`/`.rule()`/`.because()`/`.expectEmpty()` (and
    `RuleBuilder`'s `.addPredicate()`/`.addCondition()`) now return an
    independent copy instead of mutating `this` — a real bug fix (a second
    rule built from a held selection could previously inherit the first
    rule's narrowing/exclusions/id silently). Code that relied on the old
    in-place mutation (holding a builder variable across multiple mutating
    calls and expecting each call's effect to be visible through the
    original reference) will behave differently — correctly. No known
    consumer code does this; it's named here in case any does.
  - **`eess-ts`'s `layeredArchitecture()` preset's `restrictedPackages`
    option now correctly enforces.** It silently under-enforced before (a
    discarded accumulator only worked by accident under the old mutation
    semantics) — an existing ruleset using this option may see new,
    correct violations it was never actually checking for.

  **Unchanged:** predicate/condition semantics and names, rule syntax,
  `// eess-ts:disable` comment syntax, `arch-baseline.json`'s format,
  `ruleId`/`because`/`Fix:`/`Docs:` violation fields, the existing
  `eess-ts` test suite (1961 tests) — only ~13 of which needed updating,
  each because it asserted the old silent-pass as if it were a feature,
  not because any rule-authoring API changed.

  **New, exported from both `@nielspeter/eess` and `@nielspeter/eess-ts`:**
  `CollectResult`, `.expectEmpty()`/`.expectNonEmpty()` (the latter is the
  sharper opposite — it overrides a `.notExist()`-shaped condition's own
  cardinality exemption, reddening if the corpus you declared "must have
  subjects" doesn't), `marksAssertsCardinality`/`assertsCardinality` (the
  extension point for a custom `defineCondition()` to gain the same
  exemption `.notExist()` has), `Matcher`, `BaselineFilter`/`DiffFilterLike`.
  `reportViolations`/`finishPreset` are now also reachable from
  `@nielspeter/eess-ts/presets` for a standalone consumer building a custom
  preset.

  `@nielspeter/eess-md`, `-mermaid`, `-gherkin`, `-crossvalidate` ship no
  source changes of their own in this release — the minor bump tracks the
  kernel's dependency range (their `RuleBuilder<T, P>`/`correspondence()`
  usage inherits the new evidence gate for free) and, per plan 0088's own
  "family boundary" note, is a live capability the moment a consumer
  upgrades: an existing rule in any of these dialects that silently passed
  on an empty corpus will now throw too, not staged behind a later opt-in.

## 0.2.2

### Patch Changes

- 0385ecb: Violations now state what is wrong, and two-sided rules carry their own metadata
  (bugs 0122, 0113).

  **Two visible changes. No violation appears or disappears, and your baseline
  file keeps matching** — violation identity is `rule::element::message`, and none
  of those change.

  **1. The terminal report gains a `What:` line, for every rule.** The formatter
  never printed `message`. For a one-sided rule that was survivable: the element,
  the rule description and the code frame usually carry the meaning. For a
  two-sided rule `message` is the only place the finding lives, so a
  `correspondence()` failure rendered like this:

  ```
    Rule: correspondence
    CLAUDE.md:24 — 099
    Why: the ADR index is a spec: every ADR is listed, every listing is real
  ```

  — a name and a rationale, and no statement of which side drifted. It now reads:

  ```
    What: CLAUDE.md ADR index row "099" has no matching ADR file
  ```

  The whole message is rendered, not just its first line, so a `correspondence()`
  per-side `suggest` remedy — which is appended as a continuation — becomes visible
  too. It was being written and silently dropped.

  **2. `correspondence()` and `tsconfig()` violations carry `ruleId`, `because`,
  `suggestion` and `docs`.** These builders construct violations directly and had
  no path for the rule's own metadata. Concretely, `.rule({ suggestion })` on a
  two-sided rule type-checked, ran, and could never render a `Fix:` line:

  ```ts
  const v = correspondence({ left, right, keyBy })
    .should()
    .beComplete({ direction: 'left-to-right' })
    .because('an index row that names no file is a spec pointing at nothing')
    .rule({ id: 'spec/index-matches-files', suggestion: 'remove the row' })
    .violations()

  v[0].because // was undefined — now the rationale
  v[0].suggestion // was undefined — now 'remove the row'
  ```

  The rationale was the sharper loss on the `.violations()` route — ADR-008's
  caller-owns-reporting path — where it was lost in every format. `--format json`
  returned `"because": null` there; it no longer does. On the `.check()` path the
  default terminal format is unchanged for `because` (it already fell back to the
  rule's reason); `--format json` and `--format github` gain it on both routes.

  One-sided rules built with `RuleBuilder` were never affected — they thread this
  through the condition context, and are unchanged.

  **Choosing between the two remedy routes.** A rule-level `suggestion` is stamped
  onto every violation, including all three branches a `correspondence()` can emit
  — so on a `direction: 'both'` rule, one remedy is shown for "this row has no
  file" _and_ for "this file has no row", where the correct advice is opposite.
  Prefer the per-side `suggest` callbacks when the remedy differs by cause; they
  render now. Reserve `.rule({ suggestion })` for a remedy that is true of every
  way the rule can fail.

  A value a condition computed for a specific violation is never replaced by the
  rule's — `tsconfig()`'s per-key remedy and any per-element `suggestion` survive.

## 0.2.1

### Patch Changes

- README: lead with what the kernel is for rather than the retired acronym. The
  package page is a live surface — it kept showing "Executable Enforceable
  Specification System" after that expansion was removed everywhere else.

## 0.2.0

### Minor Changes

- 2f219de: Catch eess-ts up to ts-archunit 0.17.0 (plan 0071):
  - **`recommended(p)` and `agentGuardrails(p, { src })` presets** — the universal safety floor and the AI-agent-mistakes bundle, in eess's eager ADR-008 form (return `ArchViolation[]`, honour `report`/`format`/`overrides`).
  - **`explain --format agent`** — emits an imperative, sentinel-wrapped rules block for an AI agent's system prompt, built from a new `imperative` field on rule metadata (kernel).
  - **`tsconfig(p).requires(spec)`** — a Tier-1 config-assertion rule asserting resolved TypeScript compiler options (strict-family resolution, enum-by-name rendering).
  - **`eess-ts init`** — scaffolds a working setup (`arch.rules.ts` with the floor preset expanded as editable builders, `eess-ts.config.ts`, npm scripts); `--preset recommended|agent-guardrails`, `--dry-run`, `--force`, `--no-baseline`.

  Kernel: `RuleMetadata`/`RuleDescription` gain an optional `imperative` field; `dispatchRule` accepts full metadata (backward-compatible with the bare-id form).

## 0.1.1

### Patch Changes

- Verify the tokenless release pipeline (OIDC trusted publishing + provenance) end-to-end. No API changes.
