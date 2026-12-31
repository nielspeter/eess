# @nielspeter/eess-ts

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

- 7be9f1b: A condition or a predicate of your own may ask a node for its modifiers one by one, and for its JSDoc (bug 1274). `prop.isStatic()`, `prop.isReadonly()` and `method.getJsDocs()` were refused, and the rule failed with "the native view does not answer this method", though TypeScript accepts them. The guide's own examples asked all three.

  Answered now, each as ts-morph 27 and 28 answer it:
  - **modifiers**, of any node that ts-morph gives the method: `isStatic()`, `isReadonly()`, `isAmbient()`, `isParameterProperty()`, `hasModifier()`, `getFirstModifierByKind()`, the `has…Keyword()` of `export`, `default`, `override`, `accessor` and a scope, and the `get…Keyword()` of each. `getModifiers()` is answered for an index signature, a namespace, a type parameter, a constructor type and `import x = …` too, where it was refused;
  - **JSDoc**: `getJsDocs()`; of a comment `getTags()`, `getDescription()`, `getInnerText()`, `getComment()`, `getCommentText()` and `isMultiLine()`; of a tag `getTagName()`, `getTagNameNode()`, `getComment()` and `getCommentText()`.

  What the view does not answer is refused by name, as before: a refusal fails the rule and never passes it.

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

- 2e28a45: **A check that was green can turn red** (bug 1281): `notImportFrom('**/node_modules/express/**')`, which our documentation taught, passed over `import express from 'express'`. The types of `express` are in `@types/express`, and that was the only folder the import was known by. A package with no types was found by no glob on a folder at all. And without the `**/`, `'node_modules/zod/**'` found no package that lies at the root of a repository or in pnpm's store. An import of an installed package is now found by its folder, `node_modules/<package>/…`, wherever the package manager put it:

  ```ts
  // finds `from 'express'`, with its types in `@types/express` or with none
  modules(p)
    .that()
    .resideInFolder('src/domain/**')
    .should()
    .notImportFrom('**/node_modules/express/**')
  ```

  The same goes for `onlyHaveTypeImportsFrom()`, for a `!…` in `onlyImportFrom()`, and for `importFrom()` as a filter, which selects more modules, as `notImportFrom()` there selects fewer. In 33 configurations at hand, 29 of 382 such bans were blind to an import that the package's name finds, and 271 of those with no `**/`. Each finding names an import that the rule forbids. If one is meant to be there, exclude it.

  **A finding of `onlyImportFrom()` can go quiet.** `onlyImportFrom('src/**', '**/node_modules/**')` reported an import of a package with no types, and of a package's stylesheet. It lets them in now. An import of a name that is not installed is still reported.

  **A finding of `dependOn()` can go quiet.** `dependOn('**/node_modules/express/**')` reported a module that does import `express`.

  Only a glob that names the folder `node_modules` is asked of this name, so no other rule changes. A ban on a package is best written by its name, `'express/**'`, and the documentation says so now: that finds an import of a package that is not installed too, and of one in your own workspace, which its folder in `node_modules` does not.

  `doctor` called a ban by the folder of a workspace's own package "met by a package", and the ban finds nothing. It is a finding now, with what to write. For a package that is not installed `doctor` lists what to write, and exits as before.

  A finding that was there is told in the same words, so a baseline keeps its entries.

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

- 90de00a: **A check that was green can turn red, though you changed nothing.** A path glob with braces finds what each of its halves finds by itself (bug 1225). `{src/infra/**,src/old/**}` is `src/infra/**` and `src/old/**`. It was read as one text, and passed over files and imports that each half names:

  | in braces                       | what was passed over                                                                                                 |
  | ------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
  | `'{/work/p/a/**,/work/p/b/**}'` | everything: a glob that begins with `{` was asked of paths from the tsconfig's folder                                |
  | `'{**/infra/**,**/old/**}'`     | a folder `infra/` or `old/` directly beside the tsconfig                                                             |
  | `'{src/infra/**,src/old/**}'`   | in `resideInFolder()`, the files directly in the two folders; of packages, `'{zod/**,pg/**}'`, `import 'zod'` itself |
  | `'{src/infra/**,../old/**}'`    | everything: `..` was read as a range of letters                                                                      |

  So a ban finds more imports, a selection more files, and `scope` of `diagramMatchesCode()` and `embeddedDiagramsMatchCode()` more classes.

  **A finding can go quiet**, by the same: `onlyImportFrom('{zod/**,pg/**}')` was red for `import 'zod'`, and allows it now. So do `dependOn()`, `shared` of `layeredArchitecture()`, and `should().resideInFolder()`, which held a file directly in the folder to be outside it, and a glob with a `!` before its braces.
  - **A half that can find nothing is told.** In a selection, in `inFolder()` of `smells` and in `strictBoundaries()` that is one that begins with `./`, `../` or `*/`, as `'./src/old/**'` in `'{src/infra/**,./src/old/**}'`. In an import condition or filter it is one written as the import is, `'{../infra/*,zod}'`, or a folder without its stars, `'{src/infra,zod}'`. Each fails the rule, as it does by itself, and the finding names the half and what to write.
  - **A `!` that takes nothing out is told beside braces too.** `onlyImportFrom('{src/**,lib/**}', '!src/infra/**')` can find nothing, for `'src/**'` allows all that the `!` names, and so of `onlyBeImportedVia()`, `dependOn()` and a selection by `notImportFrom()`. The finding says what to write.
  - **One glob may make 256 so.** One that makes more is refused with their number: write two rules, or braces with fewer halves.
  - What a glob with braces found before, it finds still. Braces in the middle, `'src/{infra,old}/**'`, `{a}`, `{1..3}` and a glob without braces are as they were.

  If a rule turns red, each finding is a file or an import that one of the halves names, or a half that can find nothing. To forbid what is below a package and let its own name through, write `'{zod/**/*,pg/**/*}'`.

  Not yet: `resolvers()` and `schema()`, and the other dialects, read braces as before (bug 1283).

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
- 9a5f9a5: `eess-ts doctor` and `diagnose()` no longer tell you to write a glob that the same rule has already (bug 1278).
  - **A module in each of its endings** is no finding: `notImportFrom('**/src/db/db.js', '**/src/db/db.ts')` where `db.ts` is there. A glob is read against the file that an import leads to, so the first of them meets nothing, and the second does the work. `'**/db.{js,ts}'` was no finding either. In `targets` the ground of such a glob is `not-asked`.
  - **Any other glob that nothing meets** is a finding as before. Where the rule forbids what it would offer already, it says that this one can go: `"src/infra" is there (src/infra), and the rule forbids "src/infra/**" too: if it is meant, this glob can go.`

  A glob counts as beside another only where its step is as strict: one in `onlyHaveTypeImportsFrom()` does not stand for one in `notImportFrom()`. What `check` finds is as it was.

- 58c4235: **The first example of the README runs.** eess-mermaid's was refused, as a rule that asserts nothing: the words about a name select classes there, and assert nothing. It says now that every class named `…Repository` is marked `<<repository>>`. eess-md's named two frozen folders, and was refused in a project that has none. eess-ts's had no import, and the report under it was not what a run prints.
- Updated dependencies [602c9bd]
- Updated dependencies [64d1556]
- Updated dependencies [6598711]
- Updated dependencies [811cb60]
- Updated dependencies [05f114b]
- Updated dependencies [614dd17]
- Updated dependencies [9f47de8]
- Updated dependencies [f84fd3f]
- Updated dependencies [628b10b]
- Updated dependencies [96226fa]
- Updated dependencies [dc57d9b]
  - @nielspeter/eess@2.0.0

## 1.5.0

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
- Updated dependencies [a9fe802]
- Updated dependencies [fbafe04]
- Updated dependencies [42efbcc]
- Updated dependencies [96ae59a]
- Updated dependencies [62d556d]
- Updated dependencies [b488a62]
- Updated dependencies [5d6d991]
- Updated dependencies [f33d9b5]
- Updated dependencies [e8bfaba]
- Updated dependencies [d014fc0]
- Updated dependencies [b653e32]
- Updated dependencies [7883872]
- Updated dependencies [1696814]
- Updated dependencies [a3b4928]
- Updated dependencies [5c5a5c7]
  - @nielspeter/eess@1.4.0

## 1.4.0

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
  - @nielspeter/eess@1.3.0

## 1.3.0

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

- 5deac76: **`check --watch` could say `✓` over an edit that broke a rule about types** (bug 1172). A rule that reads a type, such as `haveReturnTypeMatching()`, or a function of your own that calls `getType()`, went on judging the types from before the edit until the watch was started again. A rule whose own function followed an import to the edited file was refused instead, with "differs from its view".

  The same happened after `resetProjectCache()`, so in a test suite that calls it in `afterEach` and writes its files again at the same path. In eess-ts since 1.0.0. **A check that was green can turn red**: a watch, or such a suite. A run of `check` without `--watch` was always right.

  After a reset two more things are read anew: the compiler options of a tsconfig whose `extends` base changed, and the file list of a project you hold over the reset (`pathUniverse()`, and the `ruleFiles` of `agentGuardrails`).

  A reset costs what it did where no file changed: TypeScript's program is used again. Files written in the last two seconds before they were read are read again, so a suite that writes its files for each test takes longer (eight such tests: 2.8 s of processor time, 1.9 s before).

  **One case stays as it was** (bug 1179): a project whose `_project` you read and which you hold over the reset, such as one a helper module of your rule file makes, is judged as it was when you read it, under `check --watch` too. Make the project in the rule file itself, or after each reset.

- 4891913: **`check --watch` sees an edit saved while its first run goes on** (bug 1177). The watch began when the first run had ended, so its `✓` stood over a file that breaks a rule until the next save. It begins before that run now, and such an edit is run for as soon as the run ends, as in every later run.

  **A check that was green can turn red** by it, while you watch: an error in the first run that is no finding, such as a `--baseline` file that is not JSON, is printed. Before, the watch said `Watching for changes...` and nothing else.

  **A rule file that writes a watched file on every run now runs without end from the start.** It did before from your first edit on; the watch sees what the first run writes too now. Write the file only when its text differs, or outside `watchDirs`.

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

- Updated dependencies [4a0f468]
- Updated dependencies [5cf0a98]
- Updated dependencies [4891913]
- Updated dependencies [16c7cea]
- Updated dependencies [6fae4ab]
  - @nielspeter/eess@1.2.0

## 1.2.0

### Minor Changes

- 0457171: **A JavaScript file that holds JSX was passed over by every rule, and is judged now** (bug 1164). From 1.0.0 to 1.1.0 a `.js`, `.mjs` or `.cjs` file with one JSX tag in it was read as an empty file: no call, no import, no function, no cycle through it was seen, and the run said `✓ … 0 failing`. So a React project that writes its pages in `.js` files, as many made with Create React App and Next do, was green whatever was in them. Files named `.jsx` and `.tsx` were judged. The same held for a `.js` file with types in it (`function Page(props: Props)`, `import type`). For Flow, see below.

  **A check that was green can turn red, and it is right.** Who is affected: a project whose files include JavaScript (`allowJs`, or a tsconfig over `.js` files) with JSX or types in them. Every rule looks into those files for the first time since 1.0.0: `notContain`, `notImportFrom`, `functions()`, `classes()`, slices, layers and cycles, the guardrails. Expect many findings at once if you have many such files. Look at them, mend what you can, and accept the rest in a baseline. One written by 0.16.0 matches, since that version judged these files; the one difference we know of is `expression()` in a file with Flow's `?string`. A rule with a function of your own was refused at such a file, and is judged. `jsxElements()` is of `.jsx` and `.tsx` files, as its page says, and holds nothing of a `.js` file, as before.

  **A run that was green can be refused: that is why this is a minor release.** A file that eess-ts cannot parse, most often one with a syntax error, was read as an empty file too, or only up to the error, or without the line the parser gave up on, and nothing said so (bugs 1163 and 1169). Now a project that holds a file eess-ts cannot read to its end is not judged: each of its rules is red, the first says which files, where, and what the parser met there, and no baseline, waiver or `--changed` takes it away. It had better be known than passed over, since what a rule forbids may stand in that file.

  ```
  no-eval could not be judged, so it enforced nothing in this run: … (source-file-not-read): …/tsconfig.json: this project holds a source file that eess-ts could not parse. No rule was judged, since what a rule forbids may stand in it:
    …/src/draft.ts:2: Unexpected token
  ```

  Who may meet it, and what to do:

  | the file                                                                                                                                                                                                                        | what to do                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
  | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | has an error TypeScript's compiler names at that place, or code it refuses (`class A extends B, C`)                                                                                                                             | mend it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
  | is broken on purpose: a parser's test data, a template                                                                                                                                                                          | leave it out with `exclude` in the tsconfig the rules use, and import it from no file that stays in. `exclude` does nothing for a file that `files` names: take it out of `files`                                                                                                                                                                                                                                                                                                                           |
  | is JavaScript with **Flow's own syntax**: `{\| a: string \|}`, `{ ...Props }` in a type, `{ +a: string }`, a cast `(x: any)`, `import typeof`, `opaque type`, `<T: Object>`, `Array<*>`, `useState<?string>(null)`, `component` | leave it out with `exclude`, and import it from no file that stays in: one import of it brings it back, and the project is refused again. So a project whose Flow files import each other leaves them all out. eess-ts reads what TypeScript and Flow write alike (annotations, `?string`, `import type`, as in React Native's own template) and no more. 1.1.0 passed over all of these in silence, and 0.16.0 judged most of them, so a project that comes from 0.16.0 can be refused where it was judged |
  | is saved as **UTF-16**                                                                                                                                                                                                          | save it as UTF-8                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
  | has **`<!--`** in it, outside a string, a template or a comment                                                                                                                                                                 | write `//` before it if it is a comment, `< !--` if it is code. It is a comment in a plain script and code to TypeScript, so what stands behind it was passed over                                                                                                                                                                                                                                                                                                                                          |
  | has **`-->`** at the start of a line, likewise                                                                                                                                                                                  | write `//` before it, or move `--` to the line above. It is a comment in a plain script and an error to TypeScript                                                                                                                                                                                                                                                                                                                                                                                          |
  | awaits `[]`, `{ … }` or `!a` at the top level, with no import or export above it                                                                                                                                                | write `export {}` above it, or name the file `.mts` or `.mjs`. 1.1.0 read such a file as an empty one                                                                                                                                                                                                                                                                                                                                                                                                       |

  Where TypeScript's compiler finds nothing wrong at that place and the message says nothing to write, it is a limit of eess: please report it with the message.

  A file that starts with a byte order mark and then `#!` was passed over as well, and is judged.

  **`check --watch` runs again when a JavaScript file changes** (`.js`, `.jsx`, `.mjs`, `.cjs`). It saw TypeScript files alone, so the answer on the screen was of the file as it had been.

  **`collectFunctions()` holds the exported functions and methods of a `.d.cts` and a `.d.mts` file**, as `functions()` does from this release on (bug 1160). Who is affected: a rule of your own that calls it over a project with such files, which was handed only what is written with `declare`.

### Patch Changes

- d8a2e62: **`eess-ts baseline` and `eess baseline` no longer empty your baseline when a run could not judge** (bug 1163). With one source file half written, eess-ts judges no rule, and eess-py none of those that select the file, so the findings you had accepted there are not found. The command took that for "all mended" and wrote the file without them: `Baseline updated: 1 → 0 entries`. The next `check --baseline` then failed on every one of them, and the list was gone unless git had it.

  Now the file is left as it is, the command says so and exits 1, as it did:

  ```
  Baseline NOT written: arch-baseline.json is as it was, 12 entries. No rule was judged, so nobody knows what there is to accept. Fix what is listed here, then write the baseline again:
  ```

  The same where only some of the rules could not be judged and the file would lose entries: they may be missing for that alone. That is a rule refused for a file it cannot read, one that examined nothing or could not tell of something it examined, and a rule file that did not load. Where the file would lose none, what the other rules found is written, as before, and so it is where the command only has a waiver without a reason to complain of. A finding that is mended leaves the file at the next run in which everything was judged.

  Who is affected: a script that runs `baseline` over a project with something that cannot be judged, and reads the file after exit 1. A file that would have lost entries is as it was. Where there was no file, there is none if every rule was refused; if only some were, or a rule file did not load, there is one of what the other rules found, which can be 0 entries. It accepts nothing but those.

- a32982b: The package holds its `CHANGELOG.md`, so what a release asks of you can be read in `node_modules` (bug 1166).
- 58863ee: **`comment()` finds a line comment that ends in a space or a tab, wherever it stands** (bug 1151). From 1.0.0 to 1.1.0 it passed over one before the value of a class's property or of a constant, and the rule was green:

  ```ts
  export class Cache {
    size =
      // TODO the real size, and a space after this word
      1
  }
  ```

  Code that no formatter runs over is likeliest to hold one. A function of your own was told less still: `getLeadingCommentRanges()` of the node after such a comment answered none, and the comment could be missing from `getDescendants()`.

  **`functions()` finds a comment that follows another one on its line** (bug 1154), before the function, `/** The size. */ // TODO count the keys`, or after it. From 1.0.0 to 1.1.0 `functions(p).should().notContain(comment(/TODO/))` and `noStubComments()` passed over the second one; `modules()` and `classes()` found it.

  **A function of your own that looks for doc comments is told of each one, where TypeScript has it.** One could be missing, or stand in the wrong node, with nothing said:
  - A doc comment on the line before a function's body, `() =>` and then the comment and the block, was in no node (bug 1153).
  - A doc comment before a directive (`'use client'`) stood beside its statement and not in it (bug 1150). One before a parenthesis, `/** @type {Element} */ (node)`, was the whole statement's as well as the parenthesis's (bug 1152). One before an object literal or `default:`, or before the parameter of `x => 1`, was in that node, where TypeScript has it in none, or in the function alone (bug 1153).

  **A check that was green can turn red.** Who is affected: a rule built of `comment()`, `agentGuardrails(p, { noStubs: true })` and `noStubComments()` among them, over code with a line comment that ends in a space, or with two comments on one line; and a rule with a predicate, a condition or a matcher of your own that reads comments, their nodes, or `getFullText()`, `getPos()` and `getChildren()` of the nodes around them. What it reports was there before.

  **An accepted finding can be reported once more**, against a baseline written by 1.0.0 to 1.1.0. Who is affected: a baseline that holds a finding of `comment()`, or of the two rules above,
  - on a line comment that ends in a space or a tab, or that follows one that does;
  - in a function or a class where one of the comments above is found for the first time.

  A baseline from 0.16.0 matches.

  **The line it names may not be the new one.** A baseline knows the comments of one function or member by their order, so a comment that is found for the first time and stands above an accepted one takes its place, and the accepted one is reported:

  ```ts
  /** What it does. */ // TODO nobody has seen this one
  export function load() {
    // TODO accepted long ago
  }
  ```

  The run reports line 3 and says nothing of line 1. Write the baseline again (`eess-ts baseline`) and line 1 is accepted, unseen. So before you write it again, read every such comment of the function or class that is reported, and not only the line named. The same holds for a TODO before a property's value with an accepted one inside that value.

  No other finding of eess's own rules changes by this, no finding moves to another line, and your `eess-exclude` comments hold as before.

- 20cadcd: **`functions()` holds the functions and methods of a `.d.cts` and a `.d.mts` file** (bug 1160), and of a declaration of another kind of file (`style.d.css.ts`), as it does those of a `.d.ts` file. From 1.0.0 to 1.1.0 it held only what is written with `declare`, so it passed over `export function f(): number` and every method of a class there, whatever the rule forbids.

  **A check that was green can turn red.** Who is affected: a rule built of `functions()`, `noStubComments()` and `agentGuardrails()` among them, over a project whose files include a `.d.cts` or a `.d.mts`. What it reports was there before.

  **A member with a computed name is named by its text, brackets and all** (bug 1161): `K.[/* why */ X]` and `K.[ X ]`, where 1.0.0 to 1.1.0 said `K.[X]` for both. Who is affected, and only where such a name holds a comment or spaces inside its brackets:
  - a rule that selects by that name (`haveNameMatching`, `haveMethodNamed`): write the name as it stands in the code;
  - a baseline written by 1.0.0 to 1.1.0 with an accepted finding in such a member, which is reported once more. One from 0.16.0 matches. Look at what is reported, then write the baseline again (`eess-ts baseline`).

- 58863ee: **A JavaScript project that writes its types in comments is read.** One `@typedef`, `@callback`, `@overload` or `@import` in a file refused every rule with a predicate, a condition or a matcher of your own that read the file, or that reached it from another one, and `smells.duplicateBodies()` over a function whose body holds one (bug 1140). They are read now as ts-morph reads them, and so are:
  - every type JSDoc has: `{value is Shape}`, `{string|*}`, `{Shape | function(string): Shape}`, `{Mark~options}`, `{module:name/path}`, a type on the line after its brace
  - a tag with no braces or with a piece missing: `@type Shape`, `@this Shape`, `@enum`, `` @see `area()` ``, `@param {string}` with no name

  Nothing in your rule needs to change. Of the 419 installed JavaScript files that were refused where we counted, 412 are read.

  **A check that was green can turn red.** Who is affected:
  - A rule of your own that was refused, or that you kept away from such files: it is judged there for the first time, and may find what it was written to find.
  - A rule of your own that keeps a file, a class or a type from one call to the next, in a project with such a file. What it reached from that file was another object than elsewhere, so it could pass over what it forbids (bug 1148). It finds it now.
  - **A finding you have accepted in a baseline can be reported once more**: one of `property()`, `expression()` or `comment()`, in a file with one of these comments, in a baseline written by 1.0.0 to 1.1.0. You are likeliest to meet it through `agentGuardrails(p, { noStubs: true })` (the rule `preset/agent/no-stubs`) or `noStubComments()`, which are built of `comment()`. Those versions knew such a finding by its message and not by where it stands. A baseline from 0.16.0 matches. Look at what is reported, then write the baseline again (`eess-ts baseline`).

  **Still refused, by name**, and rare: a `//` comment or an expression inside a type, a quote in a type that nothing closes, the word `@import` in prose (as in TypeScript's own `lib.dom.d.ts`), `@template [T]` with no default. The finding names the file and the form.

  In a function of your own that reads nodes: a string or a template in a comment answers `getLiteralText()`, which was refused, and `getName()` of an import or export specifier named by a string (`import { 'a b' as c }`) is `a b` without its quotes, as ts-morph has it.

- Updated dependencies [a32982b]
  - @nielspeter/eess@1.1.1

## 1.1.0

### Minor Changes

- 08c3a5e: **A file that your exclusion names, but that was judged, no longer is: a finding can go quiet.** `resideInFolder` with
  a glob whose last level before `/**` ends in a star, `'src/core/*/**'` or `'src/core/h*/**'`, left out the files
  directly in each folder it names. In an exclusion, `not(resideInFolder('src/core/*/**'))` or
  `resideInFolder('!src/core/*/**')`, those files were judged although the text excludes them, and now they are not. Look
  at each rule that holds such a glob before you upgrade.

  **A check that was green can turn red, though you changed nothing.** In a selection the same files were passed over, and
  are judged now: `modules(p).that().resideInFolder('src/features/*/**')` selects the files directly in each feature, and
  not only those a level deeper. So are the layers of `layeredArchitecture({ strict: true })` written so.

  No command shows which files a rule judged, so ask the release you have. Put each such glob in the list as your rule has
  it, with its `!` where it has one:

  ```ts
  import { modules, project } from '@nielspeter/eess-ts'

  const p = project('tsconfig.json')
  for (const written of ['src/core/*/**', '!src/core/*/**']) {
    const glob = written.replace(/^!(?!\()/, '')
    const paths = (files: readonly { getFilePath(): string }[]) =>
      files.map((file) => file.getFilePath())
    const today = paths(modules(p).that().resideInFolder(glob).subjects())
    const named = paths(modules(p).that().resideInFile(glob).subjects())
    console.log(written, { today, added: named.filter((file) => !today.includes(file)) })
  }
  ```

  Both lists are of the glob without its `!`: `today` is what it holds now, and `added` is what the upgrade adds to that. In
  a selection the `added` files are judged from then on. In an exclusion, written with `!` or inside `not(…)`, they are
  judged no longer.

  **Two rules can turn red with a finding you may not expect.** `strictBoundaries({ folders: 'src/features/*/**' })` took
  the folders inside each feature for its boundaries. It takes each feature as well now, as `'src/features/**'` always did,
  and says that `assignedFrom(…)` "gives a file to more than one slice": write `'src/features/*'`, one boundary for each
  feature, which reads the same on the release you have. And `should().resideInFolder('!src/core/*/**')` reports the files
  directly in each folder too.

  Some findings that were never true go away: `should().resideInFolder('src/core/*/**')` on a file directly in
  `src/core/http`, and `restrictedPackages` of `layeredArchitecture` on the files of a layer it allows.

  **Each glob of a selection is asked by itself.** One that is written like a folder of your project and does not match it,
  `'src/app/(staff)/**'`, now fails its rule beside one that does, in `or(…)` and in repeated `inFolder(…)` calls of a
  smells detector. The rule passed over that folder's files in silence. So does an import glob with a leading `./`, and
  one over a folder `(.)[q]`.

- 67c7758: **What your function keeps of one call is what the next call is handed.** From 1.0.0 to 1.0.7 a node was one object only within one call of your function (bug 1144). A rule whose predicate collects nodes and whose condition looks them up found none, and passed over what it forbids:

  ```ts
  const seen = new Set<SourceFile>()
  const collect = definePredicate<SourceFile>('be collected', (file) => {
    seen.add(file)
    return true
  })
  ```

  Now a node is one object per project, file and node for as long as the project's files stay unchanged, in every call, function and rule over one `project()`: in a `Set` or a `WeakSet`, as a `Map` key, with `===`. The same holds of the `ArchFunction` a `functions()` rule hands you, of the elements of `calls()` and `jsxElements()`, of a node's comment ranges, and of the files `p.getSourceFiles()` lists. It is what 0.16.0 gave. Two `project()`s over one file still hand you two objects.

  **A check that was green can turn red.** Who is affected: a rule with a predicate, condition or matcher of your own that keeps a node from one call to the next, or shares nodes with another function or rule. What it now reports was there before: look at each finding, and mend the code or accept it in your baseline. And one that was red can turn green: a condition that visits each file once, by a set of its own made outside the function, finds nothing when the same rule is evaluated a second time in one process. To start afresh for each run, clear what it keeps. eess's own rules are not affected.

  **One case is still wrong, as before: a file eess builds no view of** (bug 1148). What your function reaches from it (a file, a class, a type) is another object there than elsewhere, and so is that file itself in `p.getSourceFiles()`. Such a file is rare in TypeScript; in JavaScript it is most often one with a `@typedef`, `@callback`, `@overload` or `@import` in a comment. Keep what they say instead of the objects, which is right in every project: `file.getFilePath()`, for a class its file's path and its name, for a type `getText()`.

### Patch Changes

- f493b9d: An import rule whose glob is written with a folder's real name no longer passes over that folder when the glob
  language reads the name as syntax. `notImportFrom('src/app/(staff)/**')` reads `(staff)` as a group and asks for
  `src/app/staff/…`, so in every release so far it was green while a module imported a file of `src/app/(staff)`. The
  same held for `[...rest]`, `[[...opt]]`, `(.)photo` and `{a,b}`: folder names of a Next.js App Router project.

  **A check that was green can turn red, though you changed nothing.** Who:
  - a rule with an import condition (`notImportFrom`, `notImportFromWithOptions`, `onlyHaveTypeImportsFrom`,
    `onlyImportFrom`, `dependOn`, `onlyBeImportedVia`) or an import predicate (`importFrom`, `notImportFrom`) whose glob
    is written like a path that exists, or like an import that a module it examines holds, and does not match it. So a
    glob over an alias counts too: `'@/app/(staff)/**'` over a module that imports
    `@/app/(staff)/layout`. A glob with a leading `!` counts by what it leaves out;
  - a rule of absence over such a folder: `resideInFolder('src/app/(staff)/**').should().satisfy(notExist())`.

  The finding cannot be suppressed, and says what to write:

  ```
  A glob of this rule's import condition misses the path it is written like: "(staff)" is read as pattern syntax and not as the characters of a name, so "src/app/(staff)/**" does not name "src/app/(staff)", which exists (2 paths of that name are missed). To name "src/app/(staff)", write "src/app/\\(staff\\)/**" or "src/app/[(]staff[)]/**" (each as it is written in a rule file's string). If the pattern is what you mean, write one glob for each path it stands for ("src/a/**" and "src/b/**" for "src/(a|b)/**"). …
  ```

  The dead-glob finding of a selector gives the same escaped forms where it said to "match that level with `*`", which
  selected fewer files than the folder holds.

  Where it is an import that was passed over, the finding names it with its file and line.

  A glob over a folder that is not there is left alone: "nothing imports `src/legacy/**`" still passes. Not covered
  yet, so escape the name there yourself: braces or a group around such names, `'src/app/{(staff),(admin)}/**'`. See "A
  folder whose name holds glob characters" in `docs/core-concepts.md`.

- e0d80eb: The guide shows how to hold a site to its backend's API contract: a rule file to copy, which says that every call the site makes through its client object is an operation the backend's `openapi.json` lists. A path or a method that is not there is a finding with its file and line, and so are a path the rule cannot read and a use of the client it cannot follow (`const { get } = api`, `api[method](path)`). The backend is never read, so it can be in any language. Both READMEs link it. It is written with what the packages already have (`calls().select()`, `correspondence()` and `defineCondition()`); their code is unchanged.
- db2b738: A slice or a layer whose glob is written with a folder's real name no longer passes over that folder when the glob
  language reads the name as syntax. `slices(p).assignedFrom({ shop: '…', staff: 'src/app/(staff)/**' })` gave `staff` no
  file, and beside a live slice nothing said so: `notDependOn('staff')`, `beFreeOfCycles()` and `respectLayerOrder(…)`
  were green while `shop` imported it. `layeredArchitecture` did the same with a layer.

  **A check that was green can turn red, though you changed nothing.** Who: a rule with `assignedFrom`, or
  `layeredArchitecture`, where one glob is written like a folder that exists and does not match it. The finding names the
  slice, the folder and what to write, and cannot be suppressed:

  ```
  The glob of slice "staff" misses the path it is written like: "(staff)" is read as pattern syntax and not as the characters of a name, so "src/app/(staff)/**" does not name "src/app/(staff)", which exists (2 paths of that name are missed). To name "src/app/(staff)", write "src/app/\\(staff\\)/**" or "src/app/[(]staff[)]/**" (each as it is written in a rule file's string). …
  ```

  A layer of a `crossLayer` rule gets the same finding. Where it matched no file the rule was red already, and now says
  this in place of "matched 0 files"; where its glob matches some files and misses the folder it is written like, the
  rule was judged without that folder, and is red now. A slice of a folder that is not there is left alone.

- e4d7370: `--format github` names a file from the repository's folder, in every dialect's command line. In a GitHub Actions run a project in a subfolder of its repository, checked from its own folder, got annotations with `file=` written from that folder, which GitHub showed on no file. The path is now written from `GITHUB_WORKSPACE` where it is set and holds the file, so the annotation is shown on the pull request's file. Where the variable is not set, or does not hold the file, the path is from the folder the command runs in, as before; `formatViolationsGitHub()` called by your own code is unchanged. Two limits: a checkout that is not at the workspace (`actions/checkout` with a `path`) gets paths that begin with that `path`, and a Windows runner, whose workspace is a path of a drive, keeps the path from the working folder. GitHub's pages do not say what `file=` is read from, so this is inferred, and a step of this repository's own CI holds it.
- 98cf152: `strictBoundaries` works over folders whose names a glob reads as another pattern, such as the route groups `(shop)` and
  `(staff)` of a Next.js App Router project, `[...rest]` and `{a,b}`. It made a glob of each folder's name as it is, so
  `no-cross-boundary` failed for every such folder with a finding that told you to rewrite a glob you never wrote, and
  the only way out was to turn the rule off.

  **A check that was green can turn red, though you changed nothing.** Who: a project with such folders whose
  `no-cross-boundary` is turned off. The preset's other rules could not fail for those folders, and now can: with
  `folders: 'src/app/*'`, an import from shared code or a test into a route group is reported as into any other boundary.
  If you had turned a rule off for this, turn it on again.

  A folder that a glob reads by its own name, `[slug]` and `@slot` among them, is written as before, and a baseline over
  it still holds. A project that lies in a folder of the first kind, `my-app (copy)`, could not use the preset at all; a
  baseline taken in a checkout of another name does not match there, so take it again.

- bf306a6: The summary of `check` counts as failing only a rule that has a finding left, in every dialect's command line. With `--baseline` (and with `--changed`), a rule whose every finding was held back was still counted: three rules, two of them with an accepted finding each and one new finding of the third, read `3 of 3 rules failing · 1 violation`. It now reads `1 of 3 rules failing · 1 violation`. The findings shown and the exit code were right and do not change; a run with no baseline and no `--changed` says what it said.
- cd81e9a: The README runs the command by the package's full name, `npx @nielspeter/eess-ts …`, so npx always means
  this package. The command and what it does are unchanged: `eess-ts …` in a `package.json` script stays
  as it is.
- b253be2: **Two reads of one type are one object again.** In a predicate or condition of your own, `a.getType() === b.getType()` was false from 1.0.0 to 1.0.7 for two variables of one class, and even for one variable asked twice (bug 1146). It is true now, as in 0.16.0: also for a return type, a base type, an array's element, a union's member and a type kept in a `Set`.

  **A check that was green can turn red**, and one that was red without cause can turn green. Who is affected: a rule of your own that compares types with `===` or keeps them in a `Set` or as a `Map` key. Two object types written alike (`{ a: number }` twice) are two types in TypeScript itself, as they were in 0.16.0: compare those by `getText()`. So is a type reached from a file eess builds no view of (bug 1148; most often a JavaScript file with a `@typedef` in a comment): there too, compare `getText()`.

- a7959db: **A rule that was refused is now judged.** A rule with a predicate, a condition or a matcher of your own was refused as soon as it read a file, or your function reached one, that holds one of these (bug 1134). So was `smells.duplicateBodies()` over a function whose body holds one:
  - a name before a backtick or a quote in a JSDoc comment: ``{@link KeyObject `KeyObject`}``, ``@param [url] `HTTP` status``, `@see KeyObject's own words`
  - a name in braces or with a member after `@see`: `@see {visitNode}`, `@see KeyObject#export`
  - an accessor in an interface or an object type: `interface A { get a(): string }`

  The types of `next` and `@types/node` hold the first, so a predicate that follows every import was refused in a project that imports `next` or `next/server`. Every declaration file of `next`, `@types/react`, `@types/react-dom` and `@types/node`, and every one of TypeScript's but `lib.dom.d.ts`, is now read as ts-morph reads it. Nothing in your rule needs to change, and a rule that is judged for the first time may find what it was written to find.

  **A finding you have accepted in a baseline can be reported once more.** Who is affected: a baseline written by 1.0.0 to 1.0.7 that holds a finding of `property()`, `expression()` or `comment()` in a file with one of the forms above. You are likeliest to meet it through `agentGuardrails(p, { noStubs: true })` (the rule `preset/agent/no-stubs`) or `noStubComments()`, which are built of `comment()`. A check that was green can turn red by it, with nothing new in your code. Those versions built no tree of such a file, so they knew the finding by its message and not by where it stands, as they know it in every other file. It is known by where it stands now, as 0.16.0 knew it: a baseline from 0.16.0 that 1.0 no longer matched there matches again. Look at what is reported, then write the baseline again (`eess-ts baseline`).

  **Some comments that were read before are read otherwise, as ts-morph reads them.** You can notice it only in a function of your own that reads the nodes of a comment:
  - The JSDoc comment of a named member of a tuple, on a line of its own before the member, was missing: `getDescendants()` and the member's own children now hold it.

    ```ts
    type Row = [
      /** the first */
      first: string,
    ]
    ```

  - The empty text between two links starts where the second link does, so `getStartLineNumber()` changes where they stand on different lines.
  - A reserved word is no name: the name in `@see class` and `@see this.name` is empty, and so is the member's in `{@link Foo#default}`.
  - The name in `@param label.text[]` ends after the `[]`, and a member of a parameter (`@param {Object} opts` with `@param [opts.flip]` after it) ends where its text does, not at the end of the comment. `getPos()` of each part of `@template [T = string]` is before its spaces.

  A comment with `@typedef`, `@callback`, `@overload` or `@import` still refuses such a rule (bug 1140). Where `smells.duplicateBodies()` is refused for one, the finding now says that the limit is eess's and to leave the file out, not to fix the call.

- 6b4298e: **A rule that was refused is now judged.** A rule with a predicate or a condition of your own was refused as soon as your function reached a file in which a JSDoc name ends in a dot: `@see button-label.` with an ordinary sentence's full stop, `{@link button-label.}`, and the same after `@param` and `@extends` (bug 1132). React's own types hold such lines, so a predicate that follows imports was refused in nearly every project that uses React:

  ```
  eess-native declined rule "…" (rule-kind-not-ported): the native view of …/@types/react/index.d.ts is not built: a dotted JSDoc @see name with no name after the dot
  ```

  Your function now reads such a name as ts-morph does: a dotted name whose last part is missing. Nothing in your rule needs to change, and a rule that is judged for the first time may find what it was written to find. If you kept the walk from resolving installed packages because of this, you can take that out again. Of eess's own rules only `smells.duplicateBodies()` was refused for this, where such a comment stands inside a function's body; it is judged now.

  **A finding you have accepted in a baseline can be reported once more.** Who is affected: a baseline written by 1.0.0 to 1.0.7 that holds a finding of `property()`, `expression()` or `comment()` in a file with one of these comments. You are likeliest to meet it through `agentGuardrails(p, { noStubs: true })` (the rule `preset/agent/no-stubs`) or `noStubComments()`, which are built of `comment()`. A check that was green can turn red by it, with nothing new in your code. Those versions built no tree of such a file, so they knew the finding by its message and not by where it stands, as they know it in every other file. It is known by where it stands now, as 0.16.0 knew it: a baseline from 0.16.0 that 1.0 no longer matched there matches again. Look at what is reported, then write the baseline again (`eess-ts baseline`).

  **Some comments that were read before are read a little otherwise, as ts-morph reads them.** You can notice it only in a function of your own that compares the text or the position of a JSDoc tag, or of a name in one:
  - An `@extends` or `@augments` tag runs to the next tag or the comment's end, as an `@param` tag does: the text of `/** @extends Base */`'s has the space at its end, and where the tag stands last in a comment of several lines its text runs over the line break, so `getEndLineNumber()` is one more.
  - `@extends Base <string>` names the class `Base` with no type argument, and the name in `@see name.default` is `name.`, since a reserved word is no name there.
  - `getPos()` of the text between a name and a `{@link}` (after `@param [name]` or `@see name`), and of a type after `@param [name]`, is where the spaces before it start: earlier by as many as stand there.

  No line a node starts on changes.

  **What a refusal says to do is true.** A rule refused for a file eess cannot read was reported as misconfigured, with "Fix the call to … in this rule file", though the rule had no fault (bug 1133). It now names the file and says what to do: mend it, where it has a syntax error; else the limit is eess's, and you can leave the file out of the rule's selection, or keep a function that follows imports to the project's own specifiers. The run fails as before.

- Updated dependencies [3bb8523]
- Updated dependencies [6ed8b5d]
- Updated dependencies [06cc653]
- Updated dependencies [d1a1ad4]
  - @nielspeter/eess@1.1.0

## 1.0.7

### Patch Changes

- c396c01: A run lists two configuration findings that a reader can tell apart as two (bugs 0782 and 0621). `eess-ts check` and
  `checkAll` list a misconfiguration that several rules report once, and took two for one by their file, their rule and their
  subject alone: two failures of one code-block parser for two reasons, or two links on one line that eess-md cannot read, were
  one finding, and it said that it was reported twice. Their line, their message and their `Fix:` are compared too. A run that
  failed on such a finding may list more of them than before; no run that passed fails for it, and one that lists the same
  finding from many rules lists it once, as it did. The same holds of `eess-mermaid check` and of `dedupeConfigFindings`, which a
  script gate calls itself.
- Updated dependencies [c396c01]
- Updated dependencies
- Updated dependencies [3a7b2d3]
- Updated dependencies [328421c]
- Updated dependencies [8603c8a]
- Updated dependencies [52a6e80]
- Updated dependencies [9c9d177]
- Updated dependencies [0ca7493]
- Updated dependencies [a3b6a91]
- Updated dependencies [f42ef64]
- Updated dependencies [bb82294]
- Updated dependencies [14f8ea7]
- Updated dependencies [18aaaa8]
- Updated dependencies [88e0d3c]
- Updated dependencies [5f5d69b]
- Updated dependencies [7ef5314]
- Updated dependencies [c7481d0]
  - @nielspeter/eess@1.0.6

## 1.0.6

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

- e8c3d28: eess-ts's `generateBaseline` now says which findings it could not put in the baseline (bug 0638): a
  configuration finding, which reports that a rule could not judge, for example because its selector
  matched nothing. Up to 1.0.5 it left such a finding out and said nothing, so a script that writes its
  baseline this way looked fine over a rule that enforces nothing.
  - It prints each one to stderr, with its `Fix:` line.
  - It returns them as `refused`, a new optional member of the delta, there only where something was
    refused.

  The file it writes is the same, and **the call still returns, so the script still exits 0**. The rule is
  not lost: the next `eess-ts check --baseline` over it fails and names it, as it did before.

  **Who is affected:** a script that calls eess-ts's `generateBaseline`, usually with
  `collectViolations`. `eess-ts baseline` already listed these findings and exited 1, and is unchanged.

  **What to do now:** where such a line is printed, fix what it names (the selector, or `.expectEmpty()`
  where matching nothing is meant). To stop the script on it, test the delta:
  `if (generateBaseline(violations, path).refused) process.exitCode = 1`.

- Updated dependencies [6f5a5f6]
- Updated dependencies [6db54c5]
- Updated dependencies [576c2a7]
- Updated dependencies [80311aa]
  - @nielspeter/eess@1.0.5

## 1.0.5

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
  - @nielspeter/eess@1.0.4

## 1.0.4

### Patch Changes

- 3b472e6: A custom rule that read `type.compilerType.flags` or `symbol.compilerSymbol.flags` got `undefined`, so
  `flags & TypeFlags.Union` was `0` and the rule passed over what it forbids, with no error. Such a read is
  now refused by name (bug 0743). **A check that was green can turn red.**
  - **What was wrong.** eess-ts hands your function its own view of a node, a type or a symbol, without
    TypeScript's compiler objects behind it. A method it lacks was refused when called; a property was not.
    It held for `type.compilerType`, `symbol.compilerSymbol`, a comment range's `compilerObject`, and
    `node.getProject()`'s `compilerOptions` and `manipulationSettings`, with any ts-morph version.
  - **What you see now.** The rule fails with `EessViewError: compilerType on a Type: …`, whether the
    property is tested, compared, destructured or read through `?.`. A comment range's `wasForgotten()` and
    `getSourceFile()` are refused by name too. A name that ts-morph's object does not
    have is `undefined`, as on ts-morph's.
  - **What to do.** Ask the view: `type.isUnion()` or `type.getFlags()`, `symbol.getFlags()` or
    `symbol.hasFlags()`, `range.getPos()`, `node.getProject().getCompilerOptions()`. The guide's `definePredicate()`
    section has each.
  - **Now answered right.** `'getName' in node` is true where ts-morph's node has that method and false where
    it has not; it was true for a source file, which has none. `Node.isNode()` of a type, a symbol, a project
    or a function is false; it was true. `node.compilerNode === node.compilerNode` is true. ts-morph's guards
    for its comment nodes (`Node.isCommentStatement()`) answer on every other node, and `haveNameMatching()` and
    its siblings answer for a symbol; both were refused.
  - **What can still pass wrongly.** A member that a ts-morph newer than 28.0.0 adds is `undefined`, not refused.

- 75e4939: A custom rule that selected by `node instanceof ClassDeclaration`, or by `node.constructor`, found nothing: both
  were false for every node, so the rule passed over what it forbids, with no error. They are now answered as on
  ts-morph's own objects (bug 0748). **A check that was green can turn red**, and what it reports is what the rule
  was written to find.
  - **What is answered.** `instanceof` with any class you import from `ts-morph`, `constructor === ClassDeclaration`
    and `constructor.name`, for a node, a type, a symbol, a comment range and a project. What `asKindOrThrow()` and
    its siblings throw is an instance of ts-morph's `InvalidOperationError`.
  - **What is refused.** The same questions, where a process has loaded two copies of ts-morph, also two of one
    version, and eess-ts cannot tell which of them the rule imports. The message names both. eess-ts cannot see who asks, so
    there `expect(node).toEqual(…)`, and the message when an `expect(node)` fails, are refused too.
  - **What to do there.** Install one copy of ts-morph, or ask `Node.isClassDeclaration(node)`, which compares no class.
  - **What can still pass wrongly.** With two copies loaded, `error instanceof InvalidOperationError` is false. So is
    `instanceof` for a node of a file that eess-ts's engine has no view of, when your rule imports another copy than the
    project's. A ts-morph newer than 28.0.0 that gives a kind of node another class is answered with the old one. The
    guide's "A repository with two ts-morph versions" has the rarer cases.
  - **What else changes.** A copy of a node (lodash's `clone()`) has ts-morph's prototype, so its methods throw, as
    those of a copied ts-morph node do. After `Object.freeze(node)`, `instanceof` is refused.

- 3c2d101: In a repository with two ts-morph versions, a custom rule could compare a number from one with a constant
  of the other and pass wrongly. Such a value is now refused by name (bug 0736). **A check that was green
  can turn red.** With one ts-morph version no number changes; a tool can bring a second one (`npm ls ts-morph`
  shows them).
  - **What was wrong.** A node's `getKind()`, a type's `getFlags()` and a compiler option are answered in the
    numbers of the ts-morph the checked project installed. A rule that imports another version compares them
    with other numbers: 27 and 28 differ in 64 of 71 `TypeFlags`, so `type.getFlags() & TypeFlags.Union` was
    false for a union.
  - **What is refused.** A value the two versions number differently. The message names both ts-morphs and
    their folders. `eess-ts check` looks at the ts-morph the rule file resolves, and at any other that an
    import of it brought. A rule run by `.check()` is compared with every ts-morph its process has loaded.
  - **What to do.** Install one version, or compare by name: `type.isUnion()`, `node.getKindName()`.
  - **A right rule can be refused too**, where eess-ts cannot tell which ts-morph it compares with: a rule
    file that imports a tool with its own ts-morph, or a process that loads two. Run those rules apart.
    Vitest's `forks` and `threads` pools keep test files apart, unless `isolate` is off or a setup file imports
    the other ts-morph; `vmThreads` and `vmForks` do not.
  - **Now answered right.** `new Project(…)` handed to a rule, and a matcher of your own (`syntaxKinds`), were
    read with the working directory's ts-morph; `notAcceptParameterOfType(isString())` could miss a string
    parameter. A project is read with the ts-morph that made it, a matcher with the checked project's.
  - **What can still pass wrongly.** An imported condition, matcher or preset whose ts-morph another rule file of the
    same run, or the config file, also uses; the nodes of `project()._project` and of a `new Project(…)`,
    which answer their own ts-morph's numbers; a constant written into the rule as a number, or by a bundler;
    and a mask such as `ObjectFlags.ObjectTypeKindMask`.

  The guide's "A repository with two ts-morph versions" has each case and its remedy, for numbers and for `instanceof`.

## 1.0.3

### Patch Changes

- 2785b17: `getExportedDeclarations()` answers a file's exports from the read its view came from (bug 0727): on
  1.0.1 an export renamed in place was answered by its new name with its old declaration (`q`, whose
  node read `b = 2`).
- 2785b17: A rule judged on a handle that judged the same project before now sees the project as it is (bug
  0720): after a file was added, deleted or edited, the next rule's selection was the first rule's read on
  1.0.1, though its `getSourceFiles()` was fresh. Every read a handle keeps between requests (a rule's
  project, a preset's discovery of its rules, a check run's projects, eess-crossvalidate's projects) is
  handed out again only while every path it touched is as it was, checked once a request. The engine
  names each answer's read by its content, and a hand-written function's `getProject().getSourceFiles()`
  hands each file as the read the rule was judged on holds it: no longer one file's new text beside
  another's old, and a type it reads is of that read too. A project that changes while a rule runs
  is refused by name ("the project changed while the rule ran: run the rule again"), and an element a
  caller kept from before a change and a later rule refuses its project and its exports ("… ask for the rule's elements
  again"); 1.0.1's refusal "a file of the project changed since the engine read it" is gone. A reused
  handle's later rule pays the check, about 1.7 ms on a project of 775 files.
- 2785b17: `p.getSourceFiles()` outside a rule hands each file as the engine reads the project now (bug 0722):
  after a file was edited, a second list named the new files but handed the edited file's old text and
  statements on 1.0.1. A file object a caller kept from an older list is refused by name when it is read
  further ("the project changed on the disk since getSourceFiles() listed it: list its files again").
- 2785b17: A project's read is handed out again, to a rule and to `project(tsconfig).getSourceFiles()`, only
  while every path it touched is as it was: each file, folder and `package.json` it read, each folder its
  include walk listed, and each path module resolution probed and found absent, by its length, times of
  modification and of change, inode and device (bugs 0716 and 0717). A file created where an import now
  resolves (`lib/e.ts` beside the `lib/e/index.ts` it found), or a same-length edit that puts the time of
  modification back, is now seen by the next rule and by `getSourceFiles()`, as a fresh process sees it;
  1.0.1 kept the old read. `getSourceFiles()` of a project that has not changed answers from the list it
  kept, with no read: about 2 ms a call on this repository's `packages/ts`, where 1.0.1 read the whole
  project each time, about 150 ms (bug 0705). A path changed less than two seconds before it was read is
  not trusted, so a project read just after a build is read again until then.
- 2785b17: A rule's type read is answered by TypeScript's checker built with the `typescript` package your
  project resolves, as ADR-025 decided (bug 0725). Before, every project was checked with the TypeScript
  ts-morph bundles (5.9.2). What you may notice:
  - **Which `typescript`.** The checker resolves `typescript` from the folder of the rule's tsconfig
    (for `workspace([...])`, from the alphabetically first one, whose options it reads). Where that
    resolves none, eess-ts's own, which it now depends on (`~5.9.3`): if your project is on another
    TypeScript, npm installs this one under eess-ts. `EESS_VIEW_CHECKER_LOG=1` writes which TypeScript
    each checker used.
  - **Type answers follow your TypeScript.** On TypeScript 5.9 nothing changes but the lib files (below).
    On another version, a type's text, a lib declaration and a tsconfig's options are that version's. A
    message that holds a type text, or (on 5.9 too) a lib declaration's file, text or line, may differ,
    and a `withBaseline` entry for it then reads as new: regenerate the baseline.
  - **Lib files are your TypeScript's.** A declaration your function reads from a lib file names the
    real file: `<your project>/node_modules/typescript/lib/lib.es5.d.ts`, its text as written, at its
    line (`push` at 1347 in TypeScript 5.9.3; another version, another line), where it named ts-morph's copy in memory,
    `/node_modules/typescript/lib/lib.es5.d.ts` (compacted, `push` at line 4). A check written against
    that path (`getFilePath().startsWith('/node_modules/typescript/lib')`) matches nothing now: use
    `getSourceFile().isDeclarationFile()` and the file's name (`lib.es5.d.ts`).
  - **A `typescript` eess-ts cannot read** (one without TypeScript's JavaScript compiler API) refuses each
    rule that reads a type, by name, with the remedy; a rule that reads only nodes still runs where your
    ts-morph or that `typescript` numbers the kinds. With neither (TypeScript 7's package, which exports
    only its version, and no ts-morph installed) it is refused by name: add `ts-morph` to your
    devDependencies.
  - **ts-morph is no longer loaded** to judge, to scan comments or to check types. ts-morph itself is
    loaded only when your code asks for a ts-morph project (`project()._project`), or for a file the
    engine builds no view of (its nodes are ts-morph's own); where none resolves, that is refused, and
    the remedy is to add `ts-morph` to your devDependencies.
  - **Every number the view hands you is in your ts-morph's numbering, exactly as in 1.0.2** (bug
    0734): a node's `getKind()`, a type's `getFlags()` and `getObjectFlags()`, a symbol's `getFlags()`,
    a comment's kind and the program's numbered compiler options, and the flags you pass to
    `hasFlags()` and `getText()`. Nothing to edit: keep comparing with the enums you import from
    `ts-morph`. The ts-morph is the one your rule's project resolves (in a monorepo, the package's, not
    the root's; where the project installs none, the one the working directory resolves), and where it carries your project's TypeScript version nothing is translated. A
    project made for `project()._project` is made by that ts-morph too. If your packages install
    different ts-morph versions, keep each package's rule file in the package: a root rule file over
    such a package is answered in the package's numbering, and nothing refuses it yet (bug 0736). A value
    your ts-morph's TypeScript has no name for (a TypeScript 6 project's `target: es2025` with ts-morph 27) is refused by name with the remedy; the named checks (`type.isUnion()`, `Node.isClassDeclaration()`)
    never depend on numbering.
  - **ts-morph is a peer dependency now**: see the changeset of bug 0732 in this release.

- 2785b17: **ts-morph is now a peer dependency of eess-ts** (bug 0732), no longer a dependency, with the range
  `^27.0.2 || ^28.0.0`. eess-ts's types refer to ts-morph's (the nodes your own predicates and conditions
  receive are typed as ts-morph's), so it is a package you and eess-ts share, at the version you choose.
  Nothing to edit.
  - **npm 7 and later install it for you.** A fresh install picks 28; a lockfile that holds 27 keeps it
    until you run `npm update ts-morph`. A package manager or setting that does not install peers (Yarn,
    npm with `legacy-peer-deps`, pnpm with `auto-install-peers` off) leaves it out: add `ts-morph` to your
    devDependencies. Without it, `tsc` reports `Cannot find module 'ts-morph'` in eess-ts's declarations,
    or, with `skipLibCheck` on, reads the node types as `any` and stays green (measured).
  - **ts-morph 28 clears the `npm audit` advisories** of ts-morph 27 → `@ts-morph/common` → `minimatch`:
    28 brings `@ts-morph/common` 0.29.1 and `minimatch` 11.0.13, outside their range. On 27 they stay.
  - **ts-morph 28 carries TypeScript 6.0**, whose numbers differ from 5.9's for a type's flags; the view
    writes every number in your ts-morph's numbering (bug 0734), so a 28 on a TypeScript 5.9 project, or a
    27 on a TypeScript 6 project, answers as your imports expect.
  - **If your code imports ts-morph** (`SyntaxKind`, `Node`, its types), declare it in your own
    devDependencies anyway, as pnpm's isolated layout and Yarn PnP require. A ts-morph you pin outside the
    range makes npm refuse the install (`ERESOLVE`).

  Measured on two adopters' repositories with the peer at 28: `tsc` over every file that imports an eess
  package, 0 errors as on 1.0.2, in the same time (2.5 s); one adopter's 958 architecture tests pass; the
  other's `npm audit` goes from 4 moderate advisories to none after `npm update ts-morph`.

- Updated dependencies [ced88de]
  - @nielspeter/eess@1.0.3

## 1.0.2

### Patch Changes

- c2f904d: A call about one node the caller holds (`getElementName`, `createViolation`, `cyclomaticComplexity`,
  `linesOfCode`, `buildFingerprint`) no longer sends the node's whole file with it, and the engine no
  longer parses and walks that file again on every call (bug 0703). The file's text crosses once per
  engine handle and version of its text, and the engine keeps what it reads of it, bounded by weight;
  a file edited or moved in memory is sent again, and a handle that let a file go asks for it again. A call
  costs what its node does, flat in its file's size. Answers do not change. `extractCallbacks` still
  sends its file with every call.
- Updated dependencies [c2f904d]
- Updated dependencies [c2f904d]
  - @nielspeter/eess@1.0.2

## 1.0.1

### Patch Changes

- ef82640: eess-ts now depends on `@nielspeter/eess` `^1.0.1`, and eess-crossvalidate's peer floors on eess-md,
  eess-mermaid and eess-ts are `>=1.0.1`, the versions that carry this release's fixes (bugs 0698 to
  0709), so neither resolves beside a sibling without them.
- Updated dependencies [4c0393e]
- Updated dependencies [4c0393e]
  - @nielspeter/eess@1.0.1

## 1.0.0

### Major Changes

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

- 6decf3e: **Breaking (@nielspeter/eess-ts):** rules are judged by eess's native engine, which
  `@nielspeter/eess` loads from `@nielspeter/eess-binding`; the ts-morph engine is deleted. Verdicts,
  findings and reports are the same as before.
  - On a platform the release ships no library for, every rule fails with
    `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found and the
    platforms the release ships.
  - A rule kind, option or view method the engine does not judge is refused by name, with what to do
    instead; nothing is judged another way.
  - How often, and in what order, your own functions (predicates, matchers, `satisfy()`, `mapping()`)
    are called is not promised: the engine may ask one function over every element before the next,
    or call it once per distinct value. A pure function sees no difference; one that logs or counts its
    calls does. When several of them throw, the error reported may be another one.
  - ts-morph stays a dependency, to hand you your own nodes and for TypeScript's checker, which
    answers the type reads. `picomatch` is no longer a dependency.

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
- 6decf3e: **Breaking (@nielspeter/eess-ts, @nielspeter/eess-crossvalidate):** a path glob reads a path by its names from its roots, never by the folders the checkout sits under, and a leading `!` negates over all of them.
  - **A `!` negates over every name of a path.** `'!g'` holds for a path where `g` matches none of its names. Each name was negated alone, so `'!src/**'` held for every path (no absolute path starts with `src/`) and excluded nothing, and `'!**/deep/**'` excluded `deep/` only where no folder above the project began with a dot. `resideInFolder('!src/**')` now selects no file in or under `src/`, and eess-crossvalidate's `scope: '!**/deep/**'` leaves `deep/` out wherever the project is checked out.
  - **A path is named from its roots:** the tsconfig's directory; the repository root, for a `'**/'`-led glob; and each root's own folder name, for a `'**/'`-led glob (`'**/clean/**'` selects `/clean/src/ok.ts` of a project loaded from `/clean/tsconfig.json`). A file's absolute path is one of its names only outside every root the glob reads, or for an absolute glob (`'/abs/**'`). In a checkout at `~/src/app`, `resideInFile('**/src/**')` selected every file; it now selects the files of a `src/` folder inside the repository. This holds for every path glob (`resideInFile`, `resideInFolder`, `havePathMatching`, the presets' `include`, slices, the smells' `inFolder` and `ignorePaths`, eess-crossvalidate's `scope`) and for import targets alike (`importFrom`, `notImportFrom`, `onlyImportFrom`, `dependOn`, `onlyHaveTypeImportsFrom`: the resolved file by these names, and a bare specifier as written).
  - **A dead negated folder glob is diagnosed as one that matches nothing**, as `'!**/src/**'` is: `resideInFolder('!src/**')` over a project whose code all lives in `src/` is told why it selects nothing, not that it "matches a FILE".

  A rule that leaned on a folder above the repository names the folder from the repository instead (`'**/apps/api/**'`), or uses an absolute glob. See "How a path glob is matched" in `docs/core-concepts.md` and the migration page.

- 6decf3e: **Breaking (@nielspeter/eess-ts):** the eleven deprecated aliases are removed. Each was another name
  for a form that stays; write the form instead:

  | removed                                                        | write instead                                         |
  | -------------------------------------------------------------- | ----------------------------------------------------- |
  | `classes(p)….should().shouldResideInFile(glob)`                | `….should().resideInFile(glob)`                       |
  | `classes(p)….should().shouldResideInFolder(glob)`              | `….should().resideInFolder(glob)`                     |
  | `classes(p)….should().conditionHaveNameMatching(re)`           | `….should().haveNameMatching(re)`                     |
  | `classes(p)….should().shouldExtend(name)`                      | `….should().extend(name)`                             |
  | `classes(p)….should().shouldImplement(name)`                   | `….should().implement(name)`                          |
  | `classes(p)….should().shouldHaveMethodNamed(name)`             | `….should().haveMethodNamed(name)`                    |
  | `types(p)….should().conditionHaveNameMatching(re)`             | `….should().haveNameMatching(re)`                     |
  | `functions(p)….should().conditionHaveNameMatching(re)`         | `….should().haveNameMatching(re)`                     |
  | `modules(p)….should().notImportFromCondition(...globs)`        | `….should().notImportFrom(...globs)`                  |
  | `modules(p)….should().notImportFromConditionWithOptions(g, o)` | `….should().notImportFromWithOptions(g, o)`           |
  | `fromArrowVariableDeclaration(node)`                           | `fromFunctionInitializerDeclaration(node)` (bug 0224) |

  Only the builder methods go. The standalone conditions of the same names stay, as before:
  `shouldExtend()`, `shouldImplement()`, `shouldHaveMethodNamed()` and `conditionHaveNameMatching()`
  handed to `.should(…)` or `satisfy(…)`.

  To migrate: a rule file that still calls one of them fails to load with
  `… is not a function`; rename the call as above. Each replacement asserts exactly what its alias did,
  so verdicts and findings do not change.

  `crossLayer()` is no longer marked deprecated: use `crossProject()` for pairings that are key
  equality, and `crossLayer()` for the rest (a mapping that is not key equality,
  `satisfyPairCondition`, or 3+ layers in one rule).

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

- 6decf3e: `smells.duplicateBodies()` no longer reports call sites of one shared helper as copies when all they share is the helper's interface (bug 0229). Where two bodies are each a single call of the same function (`{ return f(…) }`), what that function fixes for every caller is not shared vocabulary: its name, the property names of the object literals passed to it, the parameter names of the functions passed to it, the callers' own parameters they pass on, and the language's globals (`String`, `undefined`, …). Two such bodies that share nothing else are not reported. Call sites whose arguments also share other names (the same calls, the same guard) are still reported, and `minDistinctVocabulary()` is unchanged.
- 6decf3e: **Breaking:** a slice rule whose `assignedFrom()` globs give one file to two slices fails with a configuration finding (bug 0685), as do `layeredArchitecture()` and `boundaries()` over such layers. A file belongs to the first slice whose glob matches it, so a later slice whose glob matches it too never holds it, and a rule over that slice passed over its dependencies: `{ all: 'src/**', inner: 'src/a/b/**' }` left `inner` empty and `respectLayerOrder('inner', 'all')` passed, where the same globs in the other order reported the violation. The finding names each pair of slices, their globs, how many files both match and one of them, in either key order, so the order of the keys no longer decides the verdict; the rule's other findings are reported beside it.

  To fix it, make the globs disjoint: narrow the broader glob (an extglob such as `src/!(a)/**` leaves a folder out) or merge the two slices. A definition whose globs match disjoint files reads as before.

- 6decf3e: **Breaking:** `smells.duplicateBodies()` orders the varying axes its message lists, and `smells.inconsistentSiblings().groupByFolder()` orders its folders, by UTF-16 code unit (`<`), the comparator eess already requires wherever a sort reaches a message or a baseline identity (`byCodepoint`). Both sorted with `localeCompare` under the machine's default locale and ICU build, so the same project gave a different message on another machine (`LANG`, `LC_ALL`), or under another Node. Where two axes vary as often, an upper-case text now comes before a lower-case one and a letter with an accent after the plain letters. A baseline entry keyed on such a message (`element::message`) can stop matching: run `eess-ts baseline` again to record the new message.
- 6decf3e: A `.ts`, `.mts` or `.cts` file's `// eess-exclude` waivers are read behind a parse of the file as TypeScript (bug 0668). The literals were masked from a parse of every file as TSX, so in a `.ts` file a generic arrow (`<T>(x: T) => x`) or a type assertion (`<T>value`) opened JSX text that swallowed every waiver after it, and a nested `eess-exclude-start` could lose its end. Those waivers now apply. A `.tsx` or JavaScript file is still read with JSX. A file whose parse made TypeScript's own walk throw (`super<T>` with no call after it, a merge-conflict marker in JSX text) failed the check; its waivers are read now.
- 6decf3e: `check --watch` re-runs when a folder is moved or renamed into, out of or within a watched directory, and after a watched file (a rule file) is saved by renaming a new file over it, as many editors save (bug 0676). A moved folder was reported by its own name, which no file pattern matches, and on Linux the events of the files a moved-in folder brings were dropped; a watched file was watched by its inode, so after such a save no later edit was seen until the watch was restarted.

### Patch Changes

- 6decf3e: eess-ts loads ts-morph, and the TypeScript it carries, on its first use rather than when it is
  imported, and a project's `getSourceFiles()` asks the native engine for its files' views when the
  caller first reads more of a file than its path (findings 6149, 6150). A run whose rules the engine
  judges whole no longer spends some 150 ms loading ts-morph, and a rule file that lists its
  project's files by path no longer builds a view of each. Nothing a rule reports changes: each file
  of the list is its `SourceFile` as before, the same object its nodes' `getSourceFile()` hands.
- Updated dependencies [092c257]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
  - @nielspeter/eess@1.0.0

## 0.16.0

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

### Patch Changes

- Updated dependencies [fa31494]
- Updated dependencies [e651544]
  - @nielspeter/eess@0.12.0

## 0.15.3

### Patch Changes

- 4451727: Depends on `@nielspeter/eess` 0.11.0, whose waiver scan reads a file that a dialect registered as text (ADR-024) from that text, never from the disk. A file on disk is read as before. None of this package's own code changes.
- Updated dependencies [a55b355]
  - @nielspeter/eess@0.11.0

## 0.15.2

### Patch Changes

- c9990ed: A configuration finding that several rules report, collapsed to one by `eess-ts check` and `checkAll`, no longer says "this one option generated N rules that cannot enforce anything" (bug 0461). That sentence was written for a preset's dead glob and was appended to every collapsed finding: an undeclared box mark reported by three hand-written rules that each enforce read as three dead rules. The note now says only what the collapse knows: "Reported N times in this run under this rule id and subject; listed once." A dead or empty selector's own message still says its rules cannot enforce anything. No rule changes verdict. A caller that matches the old note's text must update its pattern.
- Updated dependencies [c9990ed]
  - @nielspeter/eess@0.10.1

## 0.15.1

### Patch Changes

- c7dbd2d: A link's autofix rewrites its URL, and is applied once however many rules propose it (bugs 0563 and 0564).
  - eess-md: an inline link's fix span starts where its destination does, after the `](` that closes its text. It used to be the last match of the decoded URL in the link, so a title holding the same text (`[x](./old.md "./old.md")`) got the fix and the URL stayed broken. A destination the source does not write as the parser reads it (an escape, an entity) now gets no fix rather than a guess, and an autolink (`<https://…>`) carries no URL span (`MdLink.urlStart`/`urlEnd` undefined), since no fix rewrites one.
  - eess (kernel): `applyFixes` treats identical fixes (one file, one span, one replacement) as one edit, applied once. Two rules that find one broken link, such as `resolve()` and `beLinkedBack()`, used to cancel each other's fix, so `--fix --apply` skipped both. Fixes that overlap and differ are still all skipped. `ApplyResult.applied` counts distinct edits.
  - eess-ts: `eess-ts check --fix --apply` applies such a fix, and reports it once.

- 4aabc59: The terminal and plain formats print a violation's rule id (bug 0606). `formatViolations` (the terminal output of `reportViolations`, `finishPreset`, `.check()` and `.warn()`, and so of every dialect CLI) prints `Rule: <ruleId> — <description>` when the rule has an id, and `formatViolationsPlain` prefixes `[<ruleId>] ` to the violation's line. The id is the handle an `// eess-exclude` comment and a preset's `overrides` name, and only JSON and GitHub output carried it. A finding whose description is its id (the `emitter/*` findings) prints it once; a rule without an id reads as before. A caller that parses the text output must expect the id. `eess-ts check` prints through this formatter, so its terminal output carries the `Rule:` line too; none of eess-ts's own code changes.
- Updated dependencies [c7dbd2d]
- Updated dependencies [4aabc59]
- Updated dependencies [efd91e5]
  - @nielspeter/eess@0.10.0

## 0.15.0

### Minor Changes

- 87f0643: **Breaking:** a `correspondence()` counts as examined only what its checks read (bug 0400). A one-way `beComplete()` counts the side it checks, a `beComplete()` in both directions counts both sides, and `preserveRelations()` counts the left elements it compared. It used to count both sides whatever the direction, so a `left-to-right` check whose left side was empty passed with `.expectNonEmpty()` declared, because the right side's elements counted as evidence; and `.expectEmpty()` on such a check expired when the side it never reads grew. Now `.expectNonEmpty()` reds over an empty checked side, and `.expectEmpty()` holds while that side is empty. Without a declaration, a one-way check over an empty checked side still passes, as an absence assertion satisfied by emptiness, and so does a `preserveRelations()` whose non-empty sides share no key: `.expectNonEmpty()` is the only protection in both. To migrate: a rule that declared `.expectNonEmpty()` on a one-way check may now report its checked side empty, which was always true; a `preserveRelations()` whose sides share no key now examines zero; a `correspondence()` with no check chained now fails, reporting that it examined zero units, where it used to pass over non-empty sides having asserted nothing. eess-ts and eess-md re-export `correspondence()`, so a rule built through either sees the same change; eess-crossvalidate's `adrCitationsResolve`, `diagramMatchesCode` (with a one-way `completeness`) and `embeddedDiagramsMatchCode` are one-way correspondences and count the same way; only `adrCitationsResolve` takes `expectNonEmpty` (the others: bug 0544). eess-mermaid and eess-gherkin are named, at minor, because they depend on the kernel and ship its break to whoever installs them; their own rules do not change.

  `adrCitationsResolve(corpus, project, { expectNonEmpty: true })` (eess-crossvalidate) declares that the ADRs cite at least one test: zero citations is then a finding. Without it, zero citations passes, as before.

  `mergeCollectResults` declares the merged receipt empty when every member that ran declared, and at least one ran: a `notRun` member is absent and is not asked to declare. It used to require every member to declare, so a merge of one rule switched off beside members that all declared empty reported a pass without evidence. A merge whose members all never ran still declares nothing. This is the kernel's rule for every merge, so any eess-ts preset with a rule switched off and every other member declared empty now passes where it used to report a pass without evidence.

### Patch Changes

- 8685289: Examples, comments, test fixtures and the eess-md README's localized-header example use German, and the locale-collation probes use Czech, in place of the language they used before. No behaviour changes; a patch so the published README and the shipped comments carry the change.
- Updated dependencies [8685289]
- Updated dependencies [87f0643]
- Updated dependencies [cc82d23]
  - @nielspeter/eess@0.9.0

## 0.14.0

### Minor Changes

- 9675402: New (ADR-021, plan 0486): a predicate may declare that it cannot judge a subject, with the optional `Predicate.undecided(element)` returning `Undecided[]` (each a file, a line, an element and a message). `not`/`and`/`or` evaluate it in strong Kleene logic, in the kernel and in eess-ts alike. A rule selects only subjects it can decide, and reports each cause once as a finding no `.excluding()`, `.warn()`, baseline or diff-aware mode removes, wherever the rule's verdict depends on it. `.select()`, `matchingElements` and eess-ts's builders, which hand back no findings, throw an `ArchConfigError` naming the cause instead. `not(p).test` refuses a subject `p` cannot judge. The receipt carries `undecided`, the number of such causes. No existing predicate declares the member, so no existing rule changes. `matchingElements` now takes the door's name from its caller (`/internal`; every caller in the family passes one). New in `@nielspeter/eess/internal`, for dialect authors: `membership`, `partition`, `kleene`, `negatedTest`, `undecidedViolations`, `refuseUndecided`, and the types `Membership` and `Door`. eess-ts and eess-gherkin re-export `Undecided`.
- d6978d3: **Breaking:** `.expectNonEmpty()` on a `.notExist()` rule is now reported. It used to set a flag that nothing read, so the rule passed over zero subjects exactly as without it (bugs 0467 and 0466). The new finding says the rule can never pass: a selected subject fails `.notExist()`, and an empty selection fails the declaration. It is reported whether or not the selection is empty. An empty project or a dead glob is still reported first.

  To migrate, remove `.expectNonEmpty()` from `.notExist()` rules. To catch a glob typo that empties the rule, add a positive rule over the same population beside it, for example:

  ```ts
  modules(p).that().resideInFolder('src/legacy/**').should().notImportFrom('src/app/**') // reds when it selects nothing
  ```

  On positive rules nothing changes: an empty selection was already a finding.

### Patch Changes

- 94685a7: A dialect can now report why an absence rule (a `notExist()`, or any condition the kernel marks as satisfied by an empty selection) examined nothing: a new protected hook, `cardinalitySelectorFault()`, is asked after an empty source and before `.expectEmpty()`, so a broken selector is red even when declared empty (bug 0460). It is inert by default; eess-md's builders answer it. New on `@nielspeter/eess/internal` for dialect authors: `notExistCondition`, `globTextFault`, `repoRelativeCorrection`, and the types `SelectorFault`, `NotExistOptions`, `TextBase` and `GlobTextFault`. No root export changes; the hook's return type, `SelectorFault`, is on `/internal` only, so a dialect that overrides it imports it from there.

  A condition marked as asserting cardinality (a returned `notExist()`, a `correspondence` side) is now frozen. Assigning to one was never supported: `notExist().evaluate = () => []` kept the empty-selection exemption on a condition that checked nothing (bug 0462).

  eess-ts's `syntacticFault` now reads the kernel's glob-text rules; its signature and results are unchanged.

- 27e7542: A preset given a `report` mode other than `'throw'`, `'return'` or `'warn'` now throws `ArchConfigError` naming the value (bug 0508). It used to print the violations and pass, so a JavaScript rule file or a mode read from config that misspelt `'throw'` exited 0 over real violations. Omitting `report`, or passing `undefined` or `null`, still means `'throw'`.
  - eess-ts's presets (`recommended`, `agentGuardrails` and the rest) refuse the same way, and their message lists `'builders'` beside the other three, since they take it too.
  - eess-md's presets `honestyAtClose` and `adrEnforcement` finish through `finishPreset`, so a misspelt mode now throws there too (`honestyAtClose(c, { report: 'thorw' })` is this bug's reproduction).
  - eess-crossvalidate's bindings that finish through the kernel's `finishPreset` (`scenarioTestsResolve`, `scenariosCovered`, `scenarioExemptionsCurrent`, `scenarioCitationsResolve`, `tableErAgree`) refuse a misspelt mode the same way.

  TypeScript already rejected these values, so a caller whose rule file type-checks sees no change.

- Updated dependencies [e80aeb8]
- Updated dependencies [d6978d3]
- Updated dependencies [94685a7]
- Updated dependencies [9675402]
- Updated dependencies [27e7542]
- Updated dependencies [27e7542]
- Updated dependencies [7ef7a1d]
  - @nielspeter/eess@0.8.0

## 0.13.1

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

- Updated dependencies [a7420c2]
  - @nielspeter/eess@0.7.1

## 0.13.0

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

### Patch Changes

- Updated dependencies [16a5aec]
  - @nielspeter/eess@0.7.0

## 0.12.0

### Minor Changes

- 80418dd: `extendType` selects a type alias that intersects the named type

  **Breaking — a selector selects more.** Fixes
  [bug 0376](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0376-extendtype-on-a-type-alias-reads-the-alias-name.md).

  For a type alias, `extendType` tested its name against the alias's **printed** type, and for
  most aliases that is the alias's own name. So `type X = BaseConfig & { b: 1 }` — the alias
  shape most likely to mean "extends" — was never selected by `extendType('BaseConfig')`.

  It now also reads the alias's type node: an intersection member counts, written as the name,
  through an aliased import, or as an interface that reaches the type by its own chain. A rule
  selecting with `extendType` can report new violations on a tree you did not change; they are
  real. Every alias that matched before still matches, and one that only holds the type in a
  property (`{ inner: BaseConfig }`) still does not.

  Not yet covered: an alias of an intersection alias, a plain alias of a sub-interface, and a
  wrapped member like `Partial<BaseConfig> & {…}`
  ([bug 0383](https://github.com/nielspeter/eess/blob/main/work/bugs/0383-extendtype-stops-at-one-alias-level.md));
  and the older printed-type test can select by a module's file name or through some generic
  arguments, like `Map<string, BaseConfig>`
  ([bug 0384](https://github.com/nielspeter/eess/blob/main/work/bugs/0384-extendtype-printed-type-matches-by-module-path.md)).

- ae0abd7: `extend`, `implement` and `extendType` walk the inheritance chain

  **Breaking — in both directions, on purpose.** Fixes
  [bug 0295](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0295-extend-and-implement-read-only-the-direct-clause.md);
  the semantics are decided in
  [ADR-017](https://github.com/nielspeter/eess/blob/main/adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md).

  Until 0.12 these predicates read only the subject's **own** clause. `classes(p).that().extend('BaseRepository')`
  skipped every class that reached `BaseRepository` through an intermediate class. Its violations
  were never reported, and `examined` stayed above zero, so nothing noticed. Now:
  - `extend(X)` holds when `X` is an ancestor at any depth.
  - `implement(I)` holds through the class's own `implements`, an ancestor's, or an interface that
    extends `I`.
  - `extendType(X)` holds through an interface's `extends` chain.

  The same in a selector and in a condition. What moves:
  - **A selector selects more.** A rule can report new violations on a tree you did not change,
    including if you use a baseline. They are real: the grandchild breaks the rule just as a direct
    child would.
  - **A condition accepts more.** `.should().extend('BaseRepository')` stops failing a grandchild.
    `dataLayer`'s `baseClass` rule is one of these, and its own rationale says the grandchild
    conforms.
  - **Under `not(…)` both reverse.** `.that().satisfy(not(extend('Base')))` selects fewer classes,
    so a rule can stop reporting on code you did not change; a negated condition reports more.

  On its own, each predicate still holds for every class it held for before. Each level is
  compared as written and as resolved, so a base the checker cannot resolve is still matched by
  its name. See `docs/migrating-to-0.12.md`, which also shows a stopgap if you meant "directly
  extends".

### Patch Changes

- b1335f5: A deferred warning's `accepted` list now holds across checkouts of the same repository, for a builder that names its project (bug 0389). `asSeverity('warn', { accepted })` compared each finding's raw subject. Producer identities carry the absolute path, so a list written on one machine matched nothing on another, and the advice text printed the author's path for adopters to paste.

  The advice now prints a portable form: each path in the subject becomes `<root:NAME>/relative/path`, where the root is the nearest `.git` or workspace marker above the project's tsconfig and NAME is that root's `package.json` `name`. A finding matches an entry by its raw subject or by that form, so a list written before this change still matches in the checkout it was written in.

  No portable form, and so the old behaviour, for a builder that names no project, a repository without a root `package.json` name, or a path written inside prose. A finding whose own subject already contains `<root:` turns portable matching off for its rule: that rule compares raw subjects only, as before. When another finding of the rule is outside the list, the advice names those subjects and the remedy. Two known residuals are stated and tested: two different repositories that share one `package.json` name, checked by one rule file with one list, share an entry for the same relative path (this includes two same-named submodules, or a nested repository with its outer one's name); and an entry kept for a finding that spelled `<root:`, once that finding is fixed, can equal another finding's portable form.

  Kernel: `discoverNamedRepository` and `portableTokens` in `@nielspeter/eess/internal`. `portableSubjectOf` is now the one definition both baseline hashes use. Hash values are unchanged.

- cc95c48: A dead-glob finding states its scope once, and no longer chooses your fix for you

  Fixes [bug 0372](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0372-the-file-not-folder-sentence-says-it-can-never-match-twice.md).
  Message text only — no rule changes verdict, and these findings never enter a baseline.

  For a glob naming a **file** where a directory is read (`resideInFolder('**/docs/readme**')`), the
  finding in 0.11.0 had three problems in one line:
  - **It claimed its scope twice.** The headline said "can never match anything in this project" —
    correct, since the same text matches fine where that name is a directory — and the cause then
    said "so it can never match", unqualified. The cause now makes no scope claim; the headline owns
    it.
  - **It named `resideInFile()` twice**, once in the cause and once in the remedy.
  - **Its last sentence leaned toward one fix.** The cause offers two edits — `resideInFile()` for a
    file, or append `/**` for a directory — and the remedy is the last sentence, where an agent acts.
    For a `.notExist()` rule meaning a file is the common case, and widening the glob to the parent
    folder changes what the rule asserts. The remedy now defers to the cause:

  > this matches a FILE but is used where a directory is read — use resideInFile() for a file, or
  > append "/\*\*" to name the files inside a directory. Apply whichever of those two fixes you meant
  > — this rule has not been enforcing anything. Do not delete it.

  **If you match on this text,** it moved in both tools: `check`'s message and `Fix:` line, and
  `eess-ts doctor`'s advice, which reads the same table. `docs/migrating-to-0.11.md` is updated to
  quote it.

- Updated dependencies [b1335f5]
  - @nielspeter/eess@0.6.1

## 0.11.0

### Minor Changes

- 13a5240: A dead-glob finding's remedy is now right on every route, and `doctor` carries it

  Fixes [bug 0363](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0363-a-remedy-that-cannot-remediate-survives-one-input-over.md)
  and [bug 0364](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0364-doctor-states-the-cause-and-never-the-remedy.md).

  **Breaking (@nielspeter/eess-ts):** a project that was green can now report. A `.notExist()`
  rule whose selector is a `parent-dir` glob — what `resideInFolder` reads — naming a path that
  holds **no TypeScript** on disk was silent before and reports now. The commonest shape is a
  glob pointed at a non-source file:

  ```ts
  import { modules, notExist } from '@nielspeter/eess-ts'

  modules(p).that().resideInFolder('**/docs/readme**').should().satisfy(notExist())
  ```

  Measured: **0 findings before, 1 unsuppressable finding now.** The finding is correct — that
  glob can never match anything, so the rule was enforcing nothing — but it is new red on a tree
  you did not change, it cannot be suppressed by `.warn()`, `.excluding()`, an `eess-exclude`
  comment, a baseline or `--changed`, and the only exit is editing the glob. That is why this is
  a **minor** and not a patch.

  _No sibling package is bumped with it._ `eess-crossvalidate` names `eess-ts` as a
  **peerDependency** at `>=0.9.0`, and with `onlyUpdatePeerDependentsWhenOutOfRange` a minor
  stays in range — so it does not re-ship this break, its consumers bring their own `eess-ts`.
  A first draft bumped it anyway, which is the padding `RELEASING.md` warns against: the
  dependent-naming rule exists for a break travelling through `dependencies`, and the release
  gate weighed this edge at zero.

  ## Why it changed

  **An impossible `Fix:` line.** A `.notExist()` whose selector names a **file** outside your
  project — `'**/apps/legacy/src/old**'` rather than `'**/apps/legacy/**'` — was told to _"widen
  the tsconfig include"_. No `include` can make that glob match: `resideInFolder` reads the
  directory portion. The finding was right and the instruction beside it could not be carried
  out.

  The cause was two derivations of one fact. The gate that admitted the finding asked the disk
  "is there TypeScript at this path"; the message asked "did the disk decide this". Those
  disagree for a glob naming a file, so a finding was admitted for one reason and explained with
  another. There is now one owner — the route — read by the admission gate, the message and
  `doctor` alike.

  ## What you will see change
  - a glob naming a file: `Correct the selector to name the DIRECTORY you mean, or use
`resideInFile()` if you meant the file — this rule has not been enforcing anything. Do not
delete it.`
  - **`eess-ts doctor` now states the remedy**, not only the cause. It is the tool you reach for
    first, and the remedy had only ever reached `check`.
  - **`doctor --format json` changes shape for this case**: `fault` reports `'file-not-folder'`
    where it previously reported `'no-match'`, and `onDisk` is absent where it previously carried
    `'holds-typescript'`. `DiagnosticFinding` is published, so this is structured output you may
    be parsing — the values are more accurate, and they are different.
  - unchanged: a glob naming a **folder** on disk outside your project still says `Widen the
tsconfig include…`, because there the tsconfig really is the lever.

  ## If you do not want the new red

  Fix the glob — that is the whole remedy, and the finding names which of the three cases you
  are in. There is no flag to turn it off: a rule that cannot match anything is not enforcing
  anything, and
  [ADR-009](https://github.com/nielspeter/eess/blob/main/adr/009-agent-first-failure-surfaces.md)
  rule 1 is why that cannot be made suppressible.

  ## One addition to the published surface, deliberately optional

  `DiskSet` — exported from the dialect root — gains `matchesOnlyFiles?(glob)`, the kind-aware
  question `classify` cannot answer. It is **optional** so that a hand-built `DiskSet` value keeps
  compiling. A required member would have been a second, silent break: `check:release` reads the
  `**Breaking**` marker rather than prose, and `check:surface` tracks export _names_ rather than
  interface members, so neither would have caught it.

### Patch Changes

- 30e3d8c: A disk walk that gives up now says so, and the budget is 10× higher

  Fixes [bug 0359](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0359-a-disk-walk-that-gave-up-reports-nothing-and-now-decides-a-verdict.md).

  **A gate could switch itself off for a whole repository, silently.** Since 0.10.0 a
  `.notExist()` rule reports only when the filesystem contradicts the absence it asserts. That
  classification comes from a walk with an entry budget, and on exhaustion the walk answered
  "could not determine" for **every** glob at once — which means green. One repository over the
  threshold silenced every cardinality rule in the run, for a reason unrelated to any of their
  paths, and nothing said the walk had given up.

  **Two changes, and the first is the fix:**
  - **Exhaustion is now reported**, as one unsuppressable finding per run rather than one per
    rule, naming the directories that consumed the walk, largest first with their share. It
    does not say "your repository is too large" — that is not something you can act on.
    Measured: pruning removes **88.9%** of directory entries in a repository with no generated
    output at all, so a repository that exhausts is overwhelmingly carrying trees that should
    never have been walked.
  - **`ENTRY_BUDGET` is 50,000 → 500,000**, and the default prune list grows from 14 names to 30. The old cutoff fired after about **105 ms** of work while the comment justifying it
    cited a 5-second timeout — roughly 48× below its own reason. `.wrangler` is among the new
    names: one adopter measured it at **58% of their entries**, in the repository closest to
    the old budget.

  **Are you affected?** If your gates are green today, this changes nothing you can observe —
  every repository measured so far sits far inside even the old budget (this one at ~2,300
  entries after pruning; a 15-package monorepo at 16,770). If you were above it, you were
  getting a false green on every `.notExist()` rule and had no way to know.

  **One more fix, found by this one.** A tsconfig with no repository above it resolved to the
  filesystem root, and the walk read the entire disk — always, invisibly, because exhaustion
  was silent. It now answers "not determined" without walking. If you construct `ArchProject`
  values by hand with a synthetic path, this is strictly faster and the classification is
  unchanged.

  **Not addressed:** the prune list and the budget are still not configurable — see
  [bug 0369](https://github.com/nielspeter/eess/blob/main/work/bugs/0369-the-prune-list-has-no-extension-point.md).

## 0.10.1

### Patch Changes

- b691647: A ratchet broken by one character reports again

  Fixes [bug 0362](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0362-a-typod-ratchet-is-green-in-both-tools.md),
  a regression introduced in 0.10.0.

  A `.notExist()` rule whose selector reads `'./src/**'` instead of `'src/**'` reported
  **nothing** — not in `check`, not in `doctor` — while the directory it names exists, is in
  the project, and holds TypeScript. The same glob on a rule asserting something positive
  reported normally. Only the ratchet was silent.

  0.10.0 taught cardinality rules to read the filesystem, and placed that test where it also
  narrowed faults that need no filesystem at all. A `'./'` segment makes a glob match nothing
  in **any** project; the disk cannot have an opinion about it. Both tools now report a
  syntactically broken glob on a cardinality rule, and a genuinely absent path still stays
  green — that discrimination is the point, and it is pinned in both directions.

  **If you upgrade and a `.notExist()` rule starts reporting a dead glob**, it was broken
  before 0.10.0 too: 0.10.0 silenced the report, and this restores it. Fix the glob — the usual
  cause is a leading `./`.

  **The finding's own `Fix:` line is corrected too, and that is a second change.** Restoring
  the syntactic route gave the cardinality branch a second way in, and its remedy had been
  written for the first: a glob broken in every project was being told to _"widen the tsconfig
  include"_ — which no `include` can satisfy — beside a cause saying to remove the `./`. On a
  finding that no `.warn()`, `.excluding()`, comment, baseline or diff-aware mode can suppress,
  that first branch is the one an agent acts on. Three things change in the output:
  - **the remedy is chosen by the diagnosis, not the rule shape.** A broken glob now reads
    `Correct the selector — this rule has not been enforcing anything. Do not delete it.`
    The tsconfig is offered only where the tsconfig is actually the lever.
  - **the `Fix:` line names the edit.** It now carries the cause with it, so a `./` glob's
    fix line spells the change (`"./src/x/**" -> "**/src/x/**"`) instead of only saying that
    one is needed.
  - **the scope clause is keyed on the glob text alone.** A syntactically broken glob reads
    _"can never match anything in **any** project"_. **This wording changes for
    non-cardinality rules too** — in 0.10.0 they said "in this project" for such a glob,
    which understates a fault that holds everywhere. If you match on that sentence, it moved.
    No rule changes verdict, and these findings never enter a baseline.

  Neither cardinality remedy ever offers deletion, and that is pinned in both directions.

- f15ad10: Pin all six import-glob surfaces, and correct what 0.9 said widened

  No behaviour change. Two corrections to what shipped in 0.9.0, found by a retrospective
  review of [bug 0349](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0349-a-path-shaped-dependency-ban-passes-silently-under-pnpm-and-yarn.md)
  — the only change in that line of work that was merged without any review.

  **Two of six import-glob surfaces had no regression protection.** The test table claiming
  "every import-glob surface" listed four; `onlyHaveTypeImportsFrom` and the `notImportFrom`
  _predicate_ were absent, and both were measured to change under the fix. All six are pinned
  now, and reverting the shared matcher reds every one.

  **`dependOn` reports less under pnpm and Yarn, and 0.9 did not say so.** Widening a matcher
  is fail-closed for a ban and fail-open for a requirement:

  ```ts
  import { dependOn, onlyImportFrom } from '@nielspeter/eess-ts'
  ```

  `dependOn('**/logging/**')` means "this module must import logging" — an import it previously
  could not see now satisfies the requirement, so it enforces less than it did. Same inversion
  as `onlyImportFrom`, which 0.9 _did_ declare. If you rely on a loose glob in either, tighten
  it to name your own paths. `docs/migrating-to-0.9.md` is corrected.

- 50e1737: Correcting what 0.10.0's changeset promised

  0.10.0 said, of the new cardinality check: _"Are you affected? You have a rule of the form
  'this package is gone' … **You will now be told.**"_ That is true for a path-glob selector
  over a path holding TypeScript on disk. It is **false for three shapes**, and that entry has
  shipped, so the correction lands here instead of where it was written.

  If you are planting violations against your `.notExist()` rules to verify them — and you
  should — these are the ones that stay green for reasons that are not "the rule works":

  **1. A ratchet whose selector is not a path glob.** The check keys on the selector's globs,
  so a rule selecting by name, decorator, or `satisfy()` predicate is exactly as vacuous as
  before:

  ```ts
  import { classes } from '@nielspeter/eess-ts'
  ```

  `classes(p).that().haveDecorator('Deprecated').should().notExist()` gets nothing. This shape
  is taught in our own docs, so the promise reads as covering it and the mechanism does not.

  **2. A selector that is well-formed but names nothing** — a typo, or a directory renamed
  without updating the rule. It matches nothing, which is indistinguishable from the ratchet
  holding, so it stays green. Before 0.10.0 `doctor` reported it — along with every _healthy_
  ratchet, which is why that signal was narrowed. The trade was noise for silence, and it is a
  trade rather than a pure win.

  **3. A repository above the disk walk's 50,000-entry budget.** The whole classification
  degrades to "could not determine" — which means green — for every path at once, and nothing
  says so.

  `docs/migrating-to-0.10.md` now carries all three. Nothing here changes behaviour; it changes
  what we claimed.

## 0.10.0

### Minor Changes

- 415223c: A cardinality rule sees a dead selector

  **Breaking (@nielspeter/eess-ts):** a rule asserting cardinality — `.notExist()` and
  friends — now reports when it examined zero subjects **and** the path its selector names
  holds TypeScript on disk.

  Fixes [bug 0355](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0355-a-cardinality-rule-cannot-tell-none-exist-from-my-selector-broke.md).
  `.notExist()` was exempt from the dead-selector diagnosis _and_ from ADR-010's evidence
  floor — each exemption right on its own, and together they left this one rule shape with
  nothing beneath it. A `.notExist()` whose selector silently stopped matching reported
  **nothing** and exited 0, where the same selector under `notImportFrom` reported. It is the
  worst shape to lose: a ratchet is designed never to fire, so a green is unremarkable and
  nobody looks.

  **Are you affected?** You have a rule of the form "this package is gone", "nothing imports
  this any more", "this layer has no direct database access" — and its selector no longer
  reaches the code it is about. You will now be told.

  **What will NOT change.** A ratchet that is holding stays green. That is the whole
  difficulty of this fix and why it reads the filesystem rather than the glob: after you
  delete `legacy/`, `.notExist()` over `'**/legacy/**'` matches nothing **because the rule is
  working**, and a holding ratchet is indistinguishable from a broken selector by the glob
  alone. Only `holds-typescript` reports — the code you are asserting does not exist is right
  there and your rule did not see it. `absent` (the ratchet working), `no-typescript` and
  `not-determined` all stay green.

  **If a rule does start reporting**, the selector is not reaching files that exist. The
  usual causes are a tsconfig `include`/`exclude` that keeps them out of the project, or a
  glob that names a path above the tsconfig root. Fix the selector rather than deleting the
  rule — it has not been enforcing anything.

### Patch Changes

- ef97678: `doctor` and `check` agree about a healthy ratchet

  Fixes [bug 0357](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0357-doctor-reports-a-healthy-ratchet-as-a-dead-glob.md).
  `doctor` reported every healthy `.notExist()` rule as a dead glob. A rule asserting
  cardinality matches nothing _because that is what it asserts_, and `diagnose()` applied that
  exemption only in its zero-subjects branch — never on the dead-glob path a ratchet actually
  takes. So a rule doing its job was previewed as broken, and the natural response is to delete
  or "fix" it.

  `check` was already right, which is what made this worth fixing now rather than later: the
  companion release tells you to go and inspect your `.notExist()` rules, and `doctor` is what
  you would reach for first.

  Both tools now share one predicate — a dead selector on a cardinality rule is a fault only
  when the path it names **holds TypeScript on disk**. The code being asserted away is right
  there and the rule did not see it. A genuinely absent path stays silent in both tools, which
  is the ratchet working.

  **No rule changes verdict.** This is `doctor` output only; `check` is untouched, and a
  `patch` rather than a break for that reason.

## 0.9.0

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

- 69357e9: An import glob sees every package-manager layout (bug 0349)

  **Breaking (@nielspeter/eess-ts):** import globs now match across dot segments in a
  resolved path, so a rule can report imports it used to miss — and an **allowlist**
  can permit imports it used to report.

  `notImportFrom('**/node_modules/knex/**')` is the spelling for "this package,
  however it is imported". It matches the resolved target path, and picomatch's
  default stops `**` crossing a segment beginning with `.` — so under pnpm
  (`node_modules/.pnpm/knex@3/node_modules/knex/…`) and Yarn's cache
  (`.yarn/cache/knex-npm-3/…`) it matched nothing and reported a **pass**. No
  dot-directory checkout was involved; the dot segment is the package manager's own
  layout inside an ordinary tree, and this was true on every released version.

  The fix is one matcher, `importTargetMatcher`, used by all six import-glob sites.

  ## Why this is safe where the same change was rejected for source globs

  [Bug 0339](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0339-globs-match-nothing-when-the-project-sits-under-a-dot-directory.md)
  weighed `{ dot: true }` for path globs generally and rejected it: it would change
  which of **your own** files a rule reads, so `'**/*.ts'` would start matching
  `.nuxt/` content. That rejection stands and is untouched — this change is confined
  to import targets.

  You author your project's paths. You do not author `node_modules`' layout. And
  measured, the current behaviour is not safely strict, it is **inconsistent by
  package manager**: `onlyImportFrom('**/shared/**')` against a dependency's internal
  `shared/` directory _allows_ that import under a hoisted npm tree and _reports_ it
  under pnpm. Same rule, same code, same dependency, different verdict — which is the
  defect 0339 is named for, one population over.

  ## What you may see on upgrade

  _A dependency ban starts working._ If you ban by path and use pnpm or Yarn's cache,
  rules that reported nothing now report. Each is an import you had already asked to
  be told about.

  _An allowlist may permit more, under pnpm and Yarn only._ `onlyImportFrom` matching
  across dot segments brings those layouts in line with what npm already did. **A
  loose allowlist glob was always this permissive — pnpm was accidentally hiding
  it.** If `onlyImportFrom('**/shared/**')` was your intent, consider naming the
  package or the folder from the project root instead, so it cannot match a
  dependency's internals on any layout.

  _Nothing changes for a bare-specifier ban._ `notImportFrom('knex')` matches the raw
  specifier, never a path, and is unaffected on every layout.

### Patch Changes

- Updated dependencies [22bd95d]
  - @nielspeter/eess@0.6.0

## 0.8.0

### Minor Changes

- 3e15b71: `agentGuardrails` reads the whole file, not only function bodies (bug 0337)

  **Breaking (@nielspeter/eess-ts):** two rules change subject, so they report findings they
  never reported, in positions whose element name may be the FILE rather than a declaration.
  Existing baseline entries for them stop matching and their findings return as new.

  `agentGuardrails` built every rule over `functions()`, so the preset sold to agent-focused
  projects reported an `eval` inside a function and **nothing** for a bare top-level one.
  Measured: `noInlineLogic: ['eval']` reported `["c"]` inside a function and `[]` for top
  level, a class static block and a field initializer. This is
  [bug 0333](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0333-the-recommended-floor-reads-functions-only.md)'s
  defect in the sibling preset, and 0333's ruling is what fixes it: each rule reads the
  broadest subject its condition has a variant for, and **exactly one**, because the subject
  kinds nest.
  - `preset/agent/no-inline-logic/<api>` now reads the module — `moduleNotContain(call(api))`.
  - `preset/agent/no-generic-errors` now reads the module. The test that put it in scope is
    its own wording: the imperative is "Do NOT throw new Error()", not "…in a function", so a
    throw at module scope was a false green against the rule as written.
  - `preset/agent/no-stubs` and `preset/agent/no-empty-bodies` **keep** their function subject.
    A `// TODO` above a class is genuinely unreported, and that is not a defect: this rule's
    imperative says "in a function body", so the wording and the reading agree.

  ## What you may see on upgrade

  _New findings, in the positions that were silent._ A top-level `eval`, one in a static block
  or in a field initializer, and a `throw new Error()` outside any function. Read them before
  regenerating a baseline — each is a place a rule you configured was not looking.

  _`expectEmpty` no longer applies to the two rules that moved._ A module subject exists
  whenever the glob matches, so the declaration fails as the assertion it is. Delete it for
  `preset/agent/no-inline-logic/<api>` and `preset/agent/no-generic-errors`; the failure names
  the exact declaration.

  _A `// eess-exclude` comment pinned to a declaration line stops covering the finding._ A single-line
  directive covers the next line only, and for these two rules the reported line is now the **match's**
  line, not the enclosing declaration's — so an exclusion moves out from under its finding even when the
  element name does not change. This is the same break `docs/migrating-to-0.7.md` §2 recorded for
  `recommended`'s three rules, now in a second preset. The run names each one with `file:line`
  (`Exclusion comment for '<id>' at …:8 suppressed nothing`). Move the comment to the line the finding
  names, or wrap the region with `eess-exclude-start` / `eess-exclude-end`.

  **Watch the order.** A stale exclusion on its own does **not** fail the build — it prints as a
  `[eess]` warning and the run exits 0. So if you answer the red by regenerating the baseline first, you
  end up green with exclusion comments that no longer suppress anything and never will. Fix the
  exclusions before you regenerate.

  _Two weak buckets merge._ A top-level match and an object-literal match in the same file now share one
  ordinal sequence, where only the object-literal ones did before. Adding a top-level `eval` therefore
  renumbers the object-literal one and unmatches its baseline entry.

  _An element name can be the file._ A match with nothing named enclosing it is reported
  against the file (`a.ts`), and a match inside an object-literal handler is too — measured,
  a throw in `const routes = { objectHandler: () => … }` was `routes.objectHandler` under the
  function subject and is `handlers.ts` under the module subject. The finding is still
  reported; what weakened is the **name you read**, not the identity — `moduleNotContain` sets an
  `identity`, which supersedes element and message in the hash, and for this shape that identity was
  already positional under the function subject too. So the finding is no weaker than it was; it simply
  reads worse. Its baseline entry still unmatches, like every entry for these two rules, because the
  identity carries the subject kind and `function-body::` becomes `module-body::`.

  **Known limit, measured on this change.** Two findings in one file that share a weak element
  name are told apart by position, so a baseline can accept the wrong one. Measured: baseline
  two top-level `eval`s, fix the first and add a different one below — **both entries match and
  the new call is reported as nothing**, where the same edit across two named functions
  correctly reports one new. This is
  [bug 0338](https://github.com/nielspeter/eess/blob/main/work/bugs/0338-a-match-with-no-enclosing-declaration-has-a-positional-identity.md),
  which this change makes reachable through a second preset; it is not fixed here because the
  fix is a decision about what makes a finding identifiable.

- 9935eac: A path glob is no longer decided by where the project sits on disk (bug 0339)

  **Breaking (@nielspeter/eess-ts):** a rule can select more subjects than before, so
  findings may appear in a build that was green, and baseline entries may go unmatched.

  picomatch's default `dot: false` stops `**` crossing a path segment that begins with
  a `.`, and path globs are matched against the **absolute** file path. So in a
  checkout under a dot-directory — a git-worktree manager's layout, a cache
  directory, some CI workspaces — every `'**/…'` glob matched nothing, and
  `'**/…'` is the spelling the tool's own glob advice tells you to write. Measured
  over one fixture copied to two paths: `resideInFile('**/src/**')` examined 0
  subjects under a dot-segment and 1 beside it. ADR-010's guard then reported
  correct rules as enforcing nothing, with a remedy that says to widen the selector
  or declare it empty — so the honest way out of the false red was a fake green.

  The root-relative view of a path was already tried, but only for a
  project-relative glob, which made the anchored spelling the one spelling that
  never got it. Every path glob now reads both views: the absolute path, and the
  same path named from the project root. Two exclusions are kept deliberately — a
  glob carrying a `./` or `../` segment, and `'*/x/**'` — because both are reported
  as faults elsewhere and matching them here would make the tool contradict itself.

  Four surfaces were reading the absolute path **only**, so this also fixes a
  project-relative glob at each of them: the `resideInFile`/`resideInFolder`
  **conditions** (which reported every subject as a violation rather than selecting
  none), the `inconsistentSiblings` detector's `inFolder`/`ignorePaths`, and
  `strictBoundaries`' `folders` and `shared` discovery.

  `diskSet.classify` reads both views too. It is the one producer that states a fact
  about the filesystem, and under a dot-segment it reported a directory that exists
  and holds TypeScript as `absent`, whose advice says no such path was found.

  **What you may see on upgrade — in both directions.**

  _Rules that reported nothing now report._ If your project sits under a
  dot-directory, read the new findings before regenerating a baseline.

  _A build that was red can go green, and a check can stop covering files._ The same
  rule applies to exclusions: `inconsistentSiblings().ignorePaths('src/generated/**')`
  previously ignored nothing and now ignores. The `resideInFile`/`resideInFolder`
  **conditions** stop reporting every subject as a violation. `diskSet.classify` stops
  answering `absent`. If you relied on a finding you were getting, check it is still
  there.

  _Two surfaces narrow._ `onlyBeImportedVia` and `duplicateBodies`' path filters used
  to try the root-relative path for **every** glob; they now follow the same rule as
  everything else, which withholds it from a `'./x'`, `'../x'` or `'*/x/**'` glob. If
  you spell one of those, an importer that was allowed may now be reported, files that
  were ignored may now be examined, and a `duplicateBodies(p).inFolder('*/src/**')`
  can turn into an ADR-010 `examined 0` configuration finding. All three fail closed —
  they red, they do not pass quietly — and `'**/x/**'` is the spelling that works.

  _The boundaries discovery remedies changed text._ Both said the glob "is matched
  against absolute file paths" and told you to prefix `'**/'`. Both were false after
  this change, and the prefix was a no-op on a glob already starting `'**/'`. They now
  state that both views were tried and name the causes that remain. If you spell a
  `shared` glob relative-to-the-root, the `preset/boundaries/shared-discovery` finding
  that used to explain why it did not work is gone, because it now works — an accepted
  baseline entry for it will be unmatched.

## 0.7.0

### Minor Changes

- 81ec32e: **Breaking (@nielspeter/eess-ts):** the function rules now read what a function's parameters run — a
  parameter's default, and a destructured or rest parameter's defaults and computed keys at any depth
  (bug 0314). A default runs whenever its argument is omitted, and it is read as the function's code, as a
  class member's is. The rules read the body only, so `function f(g = eval('w'))` passed
  `functionNoEval` and the `recommended` floor. `functionNoSilentCatch` reads the same, and also a concise
  arrow's body, which it skipped: `() => list.map(() => { try { … } catch { … } })`.

  Affected: every function rule built on the body search — `notContain`, `contain` and `useInsteadOf` on
  `functions()`, the function variants in `rules/security`, `rules/errors` and `rules/typescript`,
  `mustCall` in `rules/architecture`, the `contain`, `notContain` and `useInsteadOf` conditions of
  `resolvers()` in `@nielspeter/eess-ts/graphql`, the `recommended` and `agentGuardrails` presets, and
  the `inconsistentSiblings` smell. A constructor's parameter property is read too:
  `constructor(readonly f = eval('w')) {}`. The metrics measure a body's shape and are unchanged, and a
  comment rule already read the parameter list.

  A green rule may report new findings, and a requirement — `contain`, `mustCall`, the good side of
  `useInsteadOf` — may now be met by a call in a default, as a class member's destructured default meets a
  class requirement since 0.6.0. Messages are unchanged. Within one function, the parameters are read after
  the body, so a finding a baseline accepted there keeps its identity. Across functions that share an
  identity scope — a static and an instance method of one name, an object literal's methods — it is not
  kept: as with any rule that reports more, a newly reported finding above an accepted one takes its
  ordinal, the accepted one is reported as new and the new one is hidden until the baseline is reviewed.
  Review those findings before regenerating it.

- faf1503: **Breaking (@nielspeter/eess-ts):** the function collection reaches three more positions, and the
  security rules read a name through its binding.

  **Positions a function rule reads (bug 0321).** `eval` passed `functionNoEval` — and the
  `recommended` floor — in a class EXPRESSION's members, anywhere inside a NAMESPACE, and an object
  literal's ACCESSORS, because the collection asked the source file for its top-level functions,
  variables and classes and nothing else. It now reads a namespace as it reads a file, a class
  expression HELD BY A VARIABLE as it reads a class, and an accessor as it reads a method. A class
  expression passed straight to a call is still not collected, with the inline functions bug 0315 left
  out on purpose. A namespace's members carry
  its path (`N.Inner.m`), a class expression's carry the binding that holds it (`Expr.m`), and an
  object literal's accessors are named by their key (`o["get x"]`). `classes()` selects every class
  declaration in a file, its namespaces included, not only the top-level ones — but not one nested
  inside another class, whose body search already reads it.

  Ruled out, and unchanged: a static block and a class field that holds no function are code a CLASS
  runs, and the class rules read both; a function passed to a call or chosen by a conditional, and a
  callback handed to a call outside any function, are anonymous inline functions the module rules
  read. The `recommended` preset builds every rule with `functions()`, so those positions are still
  not checked by the floor — recorded as a known gap rather than implied to be covered.

  **A global is read through its binding (bug 0305).** `functionNoEval`, `functionNoFunctionConstructor`,
  `functionNoConsole` and `functionNoProcessEnv` (and their class and module variants) read the name at
  the site of use, which failed both ways. A global bound to a local name first — `const ev = eval`,
  `const { log } = console`, `import { env } from 'node:process'` — was missed; a local that keeps a
  global's name — `function Function() {}`, `const console = {…}`, a parameter called `process` — was
  reported as the global. Both directions now follow the binding, as far as the file spells it out. A
  declaration that is ambient — the lib, a `.d.ts`, a `declare` in a source file — IS the global, and a
  binding that cannot be resolved falls back to the name as written, so a missing type definition
  cannot turn a rule off.

  An import of the process module is followed however it is spelled — named, default, namespace or
  renamed — and a binding this reader cannot follow falls back to the name as written, so a `process`
  imported from elsewhere is still reported as it was before. Ambient declarations — `declare global`,
  `declare module 'x'`, a `.d.ts` — are read as declarations, not as code: their contents are not
  collected as functions, and a global declared in one is still the global.

  **What changes for a green build.** A rule may report findings it could not see: a global under an
  alias, and any code in the three newly collected positions. A rule may STOP reporting a local that
  shadows a global — if a baseline accepted one of those, it is now an unmatched baseline entry.
  Resolving a binding asks the type checker, measured at about 1.5ms per file on the floor gate over
  270 files. Messages are unchanged, and a baseline entry is a hash of the rule and the finding's own text
  (`hashViolation`), not of its position in a run — so an accepted finding keeps its entry whatever is
  reported beside it. What a baseline WILL show is new entries for the newly read positions, and
  unmatched entries for any shadow it had accepted. Review those before regenerating it.

  The `#n` identities a body search assigns within one enclosing declaration are unchanged: the newly
  collected functions are separate subjects, not extra matches inside an existing one.

- 4c84df7: **Breaking (@nielspeter/eess-ts):** two searches now read shapes they passed over in silence.

  **The callback conditions read every callback a call passes (bug 0324).** `haveCallbackContaining`
  and `notHaveCallbackContaining` took an argument as a callback only when it WAS an arrow function or
  a function expression, so a handler in an options object — `use({ handler: () => … })`, the shape
  the builder's own example is written for — a method shorthand, and a callback behind parentheses
  were searched by nothing: the prohibition passed and the requirement failed, both green. They now
  take their callbacks from the same definition `within()` uses, which also reads an argument through
  parentheses, `as`, `<T>`, `satisfies` and `!` (as the function collector already read a variable's
  initializer). `within()` gains the wrapped shapes with them.

  That wrapper list now lives in one module, so it composes with the object-literal walk:
  `use({ handler: (() => …) as H })` is read by the callback conditions, by `within()` **and** by
  `functions({ includeObjectLiteralFunctions: true })` — the last a behaviour change to a shipped
  collection, which tested a property's raw initializer before. Four limits remain, named in
  `docs/calls.md` rather than left to be found: a callback a NAME refers to, one in an array or other
  collection, one held by a getter, and one nested deeper than three object literals.

  **A class comment rule reads the comments in a member's parameter list (bug 0325).** The class
  search read a parameter as code — its default, and a destructured parameter's defaults and keys — so
  `m(g = /* TODO */ 1)` and a `// TODO` on its own line before a parameter passed
  `classes().should().notContain(comment(/TODO/))` while the function rules reported both on the same
  member. A member's own docstring is still not read — on a class, a comment above a member is
  documentation, not code (bug 0307) — and a comment inside a parameter's decorator does not satisfy a
  must-contain rule, for the same reason the decorator's code does not.

  A green rule may now report findings it could not see, and a requirement — `haveCallbackContaining`,
  `contain` — may now be met by a callback or a comment that was invisible. Messages are unchanged.
  Both searches read the new shapes LAST — the callback extractor returns an unwrapped argument's
  callbacks before a wrapped one's, which `within()` inherits — so within one call and one class
  member a finding a baseline accepted keeps its identity and a newly read one is numbered after it. Across declarations that
  share an identity scope, a newly reported finding above an accepted one takes its ordinal, as with
  any rule that reports more — review those findings before regenerating a baseline.

- d9435f6: **Breaking (@nielspeter/eess-ts):** the `recommended` floor reads code outside function bodies.

  Every rule the preset built read a FUNCTION, so the floor said nothing about anything else.
  Measured over eleven positions, ten reported nothing — including a bare `eval('x')` written at the
  top of a file, under a rule named `no-eval`. Also silent: `eval` in a class's static block, in a
  field initializer, in a callback handed to a call, and a silent catch in any of those places.

  Each rule now reads the broadest subject its condition has a variant for: `no-eval`,
  `no-function-constructor` and `no-silent-catch` read the module — the whole file — and
  `no-empty-bodies` keeps its function subject, because an empty body is a fact about a function and
  has no meaning at module scope. The subject kinds nest, so a rule reads exactly one of them and no
  call is reported twice. `moduleNoFunctionConstructor` is new and exported for callers who want it
  directly.

  **A module finding now names the declaration that contains the match** — `c`, `S`, `F.x` — and the
  file only when nothing does. `element` is what `.excluding()` keys on, so this keeps working for
  the rules that changed subject; it is also a change for anyone using `modules()` rules directly and
  excluding by file name. For `moduleNotContain` and `moduleUseInsteadOf` the identity is built by the same code as before, so
  no existing baseline entry of theirs moves because of this change — though it does carry the match's
  scope, so renaming an enclosing declaration moves that entry, as it always has.

  **`moduleNoSilentCatch` is different, and its entries all move.** It is exported (`@nielspeter/eess-ts`),
  and it previously built findings with no identity and `element: 'CatchClause'` — so every
  module-scope catch in a project shared one baseline subject, and accepting one accepted another. It
  now names the declaration containing the catch and carries a per-file identity. If you baseline that
  rule, regenerate it; and an `.excluding('CatchClause')` written against the old name stops matching
  (the run reports the exclusion as unused rather than dropping it silently).

  **What an adopter has to do, in this order.**
  1. **Run the check and read the new findings first.** They are the code this floor never looked at:
     a call at top level, in a class's static block or field initializer, in a callback.
  2. **Fix or exclude what matters.**
  3. **Regenerate the baseline last.** A baseline entry carries the subject kind, so the entries for
     the three rules that changed subject no longer match and their findings return as new.

  Regenerating FIRST accepts everything — measured: `eess-ts baseline` on an upgraded project prints
  `+7, −1` and goes green, having silently accepted the bare top-level `eval` this release exists to
  report. The count is not the finding.

  **Two more things move for the three rules that changed subject**, both toward reporting rather than
  away from it:
  - **A finding's `line` is now the match's line, not the enclosing declaration's** (measured, 2 → 5
    on one fixture). An `// eess-exclude` comment placed on the declaration line no longer covers it;
    move it to the line the finding names.
  - **`element` can be LESS qualified than the function subject gave** for shapes the function
    collection named richly — `g.m` → `m`, `N.n` → `n`, `<anonymous>` → the file. An `.excluding()`
    pattern written against the old name may stop matching; the check reports an unused exclusion
    when it does, rather than dropping it silently.

  **`expectEmpty` no longer applies to those three rules.** A matched file is always a subject, so
  they are never empty. This does not go quiet: a declaration on one of them now fails as the
  assertion it is — _"asserted this rule examines nothing, and it examines …"_ — telling you to
  remove it.

## 0.6.0

### Minor Changes

- e90c13b: **Breaking (@nielspeter/eess-ts):** a broad matcher — `expression()`, or any `ExpressionMatcher`
  that names no syntax kind — now reports a match that covers exactly the same text as another node
  (bug 0322). Before, both were dropped and nothing was reported. Newly reported in a function, class
  or module body, for example:
  - a call or an assignment written as a statement without a semicolon, `legacy(1)`;
  - a shorthand property, `{ token }`, and a destructured binding, `const { token } = source`;
  - a variable declared without a value, and a type annotation, `let x: Legacy`;
  - a call's only argument or an array's only element, with or without a semicolon —
    `use(legacy(1));`, `log(config.secret);`, `[token]`.

  Every search a broad matcher takes changes the same way: `notContain`, `contain` and `useInsteadOf`
  on functions, classes and modules, and `haveArgumentContaining`, `notHaveArgumentContaining`,
  `haveCallbackContaining` and `notHaveCallbackContaining` on calls — for a match inside the argument
  or the callback. The requirements (`contain`, `useInsteadOf`'s good side, `haveArgumentContaining`,
  `haveCallbackContaining`) stop failing a body that holds such a match, and the `inconsistentSiblings`
  smell reads the same search. `call()`, `access()`, `newExpr()`, `property()` and the other matchers
  that name a syntax kind are unchanged, and so is `comment()`.

  Each match is reported once. A concise arrow whose body holds a broad match used to report the match
  and the body around it; it now reports the match alone — `() => legacy(1)` under
  `expression(/legacy/)` was two findings and is one.

  A green rule may report new findings. As with any rule that reports more, a newly reported match
  above an accepted one in the same declaration takes its ordinal in a baseline: the accepted match is
  reported as new, and the new one is hidden until the baseline is reviewed. Review that declaration's
  findings before regenerating it. Message wording is unchanged, but a class field or parameter default
  whose only match was such a shape now names the match's line rather than the initializer's first
  line; its identity is unchanged.

- 9ced7a2: **Breaking (@nielspeter/eess-ts):** the call conditions — `haveArgumentContaining`,
  `notHaveArgumentContaining`, `haveCallbackContaining` and `notHaveCallbackContaining` — now test an
  argument, and a concise callback's body, itself too (bug 0323). Before, they searched only below it,
  so an argument that is the match, or a concise arrow whose body is the match, was not seen, under
  `call()` as under `expression()`. So does a module's `notContain`/`contain` under
  `{ scopeToModule: true }` for a top-level initializer. Newly reported, for example:
  - `use(legacy(1))` under `notHaveArgumentContaining(call('legacy'))`;
  - `app.get('/', () => db.query(sql))` under `notHaveCallbackContaining(call('db.query'))`;
  - `const env = process.env` under `modules(p).should().notContain(access('process.env'), { scopeToModule: true })`.

  `haveArgumentContaining`, `haveCallbackContaining` and `contain` stop failing such code. The callback
  conditions still search a block body below its braces, as a function's own body is searched; the
  argument conditions read a callback argument whole, as before. A broad match inside a concise body is
  reported once, not beside the body around it. A `call()` or `access()` given a regex can now match an
  argument and a call or access inside it, as it already did one level down: `call(/legacy/)` reports
  both `legacy(1).then()` and `legacy(1)` in `use(legacy(1).then())`. No shipped rule or preset uses
  these conditions or `scopeToModule`.

  A green rule may report new findings. Messages are unchanged. Within one call, or one initializer, a
  newly reported match on the argument, the callback body or the initializer itself is numbered after
  the matches below it. Across calls in one declaration, or statements of one module, it is not: as with
  any rule that reports more, a newly reported match above an accepted one takes its ordinal in a
  baseline — the accepted match is reported as new, and the new one is hidden until the baseline is
  reviewed. Review that declaration's findings before regenerating it.

- dfdf40e: **Breaking (@nielspeter/eess-ts):** a class body rule that forbids something now reads all the code a class
  runs (bug 0307). One that requires something is unchanged, and still reads only its members' code.
  - `classes(p).should().notContain(…)` and `classNotContain`, and the banned half of
    `.useInsteadOf(…)` and `classUseInsteadOf`, now also read every decorator expression — on the
    class, its members, accessors and parameters — computed member names and the `extends`
    expression. `@Module({ path: process.env.X })`, `extends Mixin(Base, process.env.X)` and
    `extends (Base as any)` used to pass.
  - `classes(p).should().contain(…)` and `classContain`, and the replacement half of
    `useInsteadOf`, are unchanged: they still read member code only — bodies, parameter defaults,
    property initializers and static blocks — so a decorator, a computed name or the `extends` expression — `@Inject(getRepositoryToken(User))`
    included — does not satisfy a must-contain rule like `classMustCall(/Repository/)`. The line is
    drawn by position: a call in member code still does, a DI lookup such as
    `private users = inject(getRepositoryToken(User))` included.

  Affected, because they are built on those conditions: `noEval`, `noFunctionConstructor`,
  `noProcessEnv`, `noConsoleLog`, `noConsole` and `noJsonParse` in `rules/security`; `noGenericErrors`
  and `noTypeErrors` in `rules/errors`; `noTypeAssertions` and `noNonNullAssertions` in `rules/typescript`; and the `dataLayerIsolation` preset's
  `preset/data/typed-errors` rule.

  A green must-not-contain rule may report findings in those positions, including a name in `extends` that a broad `expression()` matcher matches, and a comment trailing a
  decorator or `extends` (`@ApiProperty() // TODO`) under a `comment()` rule. `implements` is type-only and docstrings are not code,
  so neither is read.

  For every member, the walk reads what it read before this release first and anything new after, so a
  finding a baseline accepted keeps its identity — also beside a getter and its setter, or a static and
  an instance member of one name.

- 9b91ed7: **Breaking (@nielspeter/eess-ts):** the class body conditions — `classes(p).should().contain(…)`,
  `.notContain(…)` and `.useInsteadOf(…)` — now search the code each member of a class runs: method,
  constructor and accessor bodies, every parameter's default value, property initializers (including
  arrow-function properties) and static blocks (bug 0300). They searched method, constructor and
  accessor bodies only, so a read in a field initializer, a static field, a parameter default or a
  static block passed.

  Affected, because they are built on those conditions: `noEval`, `noFunctionConstructor`,
  `noProcessEnv`, `noConsoleLog`, `noConsole` and `noJsonParse` in `rules/security`; `noGenericErrors`
  and `noTypeErrors` in `rules/errors`; `noTypeAssertions` and `noNonNullAssertions` in
  `rules/typescript`; `classMustCall` in `rules/architecture`; and the `dataLayerIsolation` preset's
  `preset/data/typed-errors` rule.

  A green class rule may report findings in those positions, and a `contain` rule may now pass where a
  call sat in a field initializer.

  A trailing comment on a property (`field = 1 // TODO`) is member code too, so a `comment()` rule may
  report it.

  Not changed: docstrings are still not searched.

  Every member body is searched before anything the walk did not read before — parameter defaults,
  property initializers, static blocks — so a finding a baseline accepted keeps its identity and a new
  one is numbered after it, also beside a getter and its setter, or a static and an instance member of
  one name.

- 59203b2: **Breaking (@nielspeter/eess-ts):** five class rules that walked their own list of members now read
  more of a class, each as below (bug 0306).
  - `noSilentCatch` now reports a silent `catch` anywhere a class runs code — member bodies, parameter
    defaults, property initializers (an arrow-function event handler included), static blocks,
    decorators, computed names and `extends`. It read methods, constructors and accessors only.
  - `noMagicNumbers` now reports a magic number anywhere in a class's member code — method,
    constructor and accessor bodies, parameter defaults, property initializers and static blocks. It
    read methods only, and not even constructors or accessors. Decorators, computed names and
    `extends` are not read: a number in `@Max(150)` or `@Column({ precision: 12 })` is named by the
    decorator that takes it.
    - A finding names the member the number sits in — `Class.constructor`, `Class.static` for a static
      block, `Class.limit` for an accessor — and a number in a method keeps its message.
    - A number that is the whole value of one of the class's own properties or its members' parameter
      defaults — `private timeout = 5000`, `retry(attempts = 3)`, `static readonly LIMIT = 5000 as const`
      — is named by it and is not reported. It is read through a `-` or `+` sign, parentheses, `as`,
      `<T>`, `satisfies` and `!`.
    - A number named any other way is reported, and these are the new findings to expect most: a value
      in a keyed table a property holds (`static readonly Status = { OK: 200 }` reports 200), an array
      element, the default of a function-valued property's parameter, and a local constant in a member
      (bug 0317). A number inside a larger initializer or default is reported
      (`constructor(x = 4444 * 2)`), and so is one in a function or class nested inside a member, as it
      was before.
    - A number is read by its value: `5_000` is reported as 5000 and matches `allowed: [5000]`. It was
      reported as `NaN` and matched nothing.
    - The description changes from `have no magic numbers in method bodies` to
      `have no magic numbers in member code`: the old one names a scope the rule no longer has.
  - `maxCyclomaticComplexity`, `maxMethodLines` and `maxParameters` now measure a property whose value
    is a function — `onClick = () => {…}`, `onLoad = function () {…}`, also inside parentheses or behind
    `as`, `<T>`, `satisfies` or `!` — as a callable member, named `Class.onClick`. They measured
    methods, constructors and accessors only. A static block, a parameter default, a function nested in
    a property's value such as `debounce(() => {…})`, and a property holding anything else are not
    callable members and are still not measured; `maxClassLines` counts them. Their descriptions,
    `have no method with …`, are unchanged: a function-valued property is still read as a method there.

  **Baselines.** A baseline identity includes the rule's description, so every baselined
  `noMagicNumbers` finding is reported again, and eess-ts's notice says a description change is not new
  rot. For this upgrade that is not the whole story: the rule now also reads constructors, accessors,
  property initializers and static blocks, so regenerating the baseline accepts genuinely new findings
  along with the returning ones. Review the new entries before committing it.

  Findings `noSilentCatch` and the metrics rules already reported keep their identity: declared members
  come first, and a member's message and qualified name are unchanged.

- 83aa0f8: **Breaking (@nielspeter/eess-ts):** the class body search reads the code a destructured parameter of
  a method, constructor or accessor runs at each call (bug 0309): each binding element's computed key
  and default, at any depth — `m({ a = eval('x') } = {})`, `n([b = load()] = [])`,
  `t({ [key()]: value } = {})`. Both reaches read it, because it runs on every call as a plain default
  does. A computed key inside a destructured parameter is therefore member code, unlike a computed
  member name, which runs once when the class is defined.

  Affected, because they are built on the class body search: `contain`, `notContain` and
  `useInsteadOf` on classes; `noEval`, `noFunctionConstructor`, `noProcessEnv`, `noConsoleLog`,
  `noConsole` and `noJsonParse` in `rules/security`; `noGenericErrors`, `noTypeErrors` and
  `noSilentCatch` in `rules/errors`; `noTypeAssertions` and `noNonNullAssertions` in `rules/typescript`;
  `noMagicNumbers` in `rules/code-quality`; `classMustCall` in `rules/architecture`; and the
  `dataLayerIsolation` preset's `preset/data/typed-errors` rule.
  - A green class rule may report findings there — `constructor({ config = {} as Config } = {})` is now
    a `noTypeAssertions` finding.
  - A red must-contain rule may turn green: a class whose only matching call sits in a destructured
    parameter now contains it, for `contain`, `classMustCall` and the replacement half of
    `useInsteadOf`.
  - The `recommended` preset and `agentGuardrails` run function rules, which still read no parameter
    default (bug 0314), so this change does not change them.

  `noMagicNumbers` names a number that is the whole default of a binding element in a parameter of one
  of the class's own members, as it names a parameter's default: `retry({ attempts = 3 } = {})` is not
  reported. A number inside a larger default is — `outer({ timeout } = { timeout: 5000 })` included —
  and so is one in a computed key, or in a function nested inside a member.

  This change moves no existing identity: the search reads these positions after everything it read
  before, so a new match is numbered after the old ones in its member.

- 1c76505: **Breaking (@nielspeter/eess-ts):** `functions()` collects a class's constructor, accessors and
  function-valued properties, and a function behind a wrapper (bug 0315). Beside a class declaration's
  methods it collects the constructor with a body, each getter and setter, and each property whose value
  is a function, named `Class.constructor`, `Class.get x`, `Class.set x` and `Class.handler`. A variable
  or property whose function sits behind parentheses, `as`, `<T>`, `satisfies` or `!` is collected as
  that function. No function rule read any of these, so `eval` in a constructor, a getter or an
  arrow-function property passed `functionNoEval` and the `recommended` preset. A class expression's
  members, a namespace class's, an object literal's accessors, a static block and a function a variable
  holds through a call or a conditional are still not collected (bug 0321).

  What changes for a rule you already run:
  - **A prohibition** — `notContain(...)`, `functionNoEval`, `functionNoSilentCatch`, `noStubComments`
    and the like — reads the new members and reports what it finds there.
  - **A requirement** judges the new members too: `beAsync()`, `contain(...)`,
    `acceptParameterOfType(...)`, `haveReturnTypeMatching(...)` (a constructor returns its class, a
    setter `void`), `haveNameMatching(...)` (an accessor's name holds a space, `Class.get x`) and
    `beExported()` (a member is exported when its class is). Where a constructor or an accessor cannot
    comply, narrow the rule: `functions(p).that().areNotOfKind('constructor', 'getter', 'setter')`.
  - **The ceilings** `maxFunctionComplexity`, `maxFunctionLines` and `maxFunctionParameters` measure the
    new members.
  - **`noEmptyBodies`** reports an empty accessor, an empty function-valued property such as a no-op
    `onChange = () => {}`, and an empty constructor that does nothing. It does not report an empty
    constructor whose every parameter is a parameter property, `constructor(private readonly db: Db) {}`,
    or a `private` or `protected` constructor that takes no parameter.
  - **`resolvers()`** in `@nielspeter/eess-ts/graphql` leaves out constructors and accessors, so a getter
    written as a field resolver is not read.
  - The `recommended` and `agentGuardrails` presets and the `duplicateBodies` and `inconsistentSiblings`
    smells are built on the collection and see the new members. `includeMethods: false` leaves out every
    class member, not only methods.

  New: `areOfKind(...)` and `areNotOfKind(...)`, as predicates and on the function builder, select by
  `FunctionKind`: `'function'`, `'method'`, `'constructor'`, `'getter'`, `'setter'` or `'property'`.
  An object literal's method shorthand is a `'method'`, and a function it holds a `'function'`. Naming no
  kind, or a string that is not a kind, throws `ArchConfigError`.

  **Baselines.** Every function collected before keeps its name, so a finding reported before keeps its
  identity. A finding in a new member is not in your baseline and fails the check; regenerating the
  baseline accepts all of them, so read them first.

  **Measured** on eess, NestJS's packages and its sample and integration apps, TypeORM and PixiJS, with
  the presets' collection options, for the ten rules below. No finding reported
  before was lost, compared by file, element and message. Added across the five: duplicate bodies at 0.9
  similarity 21, `functionNoGenericErrors` 19, `maxFunctionParameters(4)` 18, `maxFunctionLines(50)` 10,
  `noStubComments` 9, `maxFunctionComplexity(10)` 6, `noEmptyBodies` 2, `functionNoSilentCatch` 1,
  `functionNoEval` and `functionNoFunctionConstructor` 0. Without the `noEmptyBodies` exemption a
  prototype reported 199 more, every one a constructor whose every parameter is a parameter property. `resolvers()`,
  `inconsistentSiblings` and the requirement conditions were not measured.

- e96834b: **Breaking (@nielspeter/eess-ts):** `extend()`, `implement()`, `extendType()`, `haveDecorator()`
  and `haveDecoratorMatching()` now match a direct base however it is written (bug 0296): through
  an aliased import (`extends Base`, where `Base` is `BaseRepository` imported under another name),
  a namespace member (`extends base.BaseRepository`) or a mixin call
  (`extends Scoped(BaseRepository)`), as well as by its written name.

  Used as a selector, each can now select classes it used to skip, so a green rule may report new
  findings. Used as a condition, `extend()` and `implement()` stop reporting classes whose base was
  written through an alias. The `dataLayer` preset's base-class rule uses `extend()`.

  Only the direct base is read. A class that reaches the base through an intermediate class is still
  not matched; that is bug 0295.

- 2630112: **Breaking (@nielspeter/eess-ts):** `noProcessEnv`, `functionNoProcessEnv` and `moduleNoProcessEnv`
  now report `process.env` read through a string-keyed bracket (`process['env']`) or a global object
  (`globalThis.process.env`, and `window`, `self` and `global`) (bug 0297). They matched the text
  `process.env` only, so those reads passed.

  A green rule may report new findings. The message is unchanged — `access to 'process.env'` — so a
  baseline keeps its count of accepted findings. Which read an entry covers can move: identities are
  numbered within a member, so a newly reported read above an accepted one takes its ordinal. The
  accepted read is then reported as new, and the new one is hidden until the baseline is reviewed.

  Still not reported:
  - an environment read through a local binding, `const { env } = process` or
    `import { env } from 'node:process'`, which needs the binding followed (bug 0305);
  - `import.meta.env`, a bundler convention outside the rule's name.

  Reading names rather than bindings cuts the other way too (bug 0305): a local named `global`,
  `window` or `self` is read as the global object, so `function f(global: Config) { return
global.process.env }` is newly reported.

- 45a8ee3: **Breaking (@nielspeter/eess-ts):** the `eval`, `Function` and `console` security rules —
  and the `recommended` floor, which uses the first two — now report the global however its
  name is spelled at the site of use (bug 0301). Newly reported:
  - `globalThis.eval(…)`, `window['eval'](…)` and the indirect `(0, eval)(…)`, and the same
    through `self` and `global`
  - `Function(…)` called without `new`, and `new globalThis.Function(…)`
  - `console['log'](…)` and `globalThis.console.log(…)`

  A codebase that was green may now report these. A member of an ordinary object that shares
  the name, such as `obj.eval()`, is not reported.

  `noFunctionConstructor`'s description changes from `new 'Function'` to `Function constructor`,
  because it now also matches a call. A finding of that rule already recorded in a baseline is
  reported once more; review it and regenerate the baseline. The other rules keep their
  descriptions, so their messages are unchanged. A baseline keeps its count of accepted findings,
  but which finding an entry covers can move: identities are numbered within a declaration, so a
  newly reported `globalThis.console.log(…)` above an accepted `console.log(…)` takes its ordinal,
  and the accepted call is reported as new until the baseline is reviewed.

  The rules read names, not bindings, and that cuts both ways (bug 0305). A global bound to a
  local name first — `const ev = eval`, `const { log } = console` — is still not reported. And a
  local declaration that shadows a global is reported as if it were the global: a local function
  named `Function`, called without `new`, is newly reported by this change, alongside the local
  `class Function` and `const console` that were reported before.

- 39614dc: **Breaking (@nielspeter/eess-ts):** the security rules — `noEval`, `noFunctionConstructor`,
  `noConsole`, `noConsoleLog` and `noProcessEnv`, in every variant, and the `recommended` floor, which
  uses `functionNoEval` and `functionNoFunctionConstructor` — now read a global's name through a type
  assertion (`as`, `<T>`), a `satisfies` expression and a non-null assertion (`!`), none of which
  changes the value at run time, and through more than one leading global object (bug 0308). Newly
  reported, for example: `(globalThis as any).process.env`, `process!.env`, `(eval as any)('1')`,
  `new (globalThis as any).Function(…)`, `console!.log(…)` and `window.self.eval(…)`.

  A green rule may report new findings. Messages are unchanged. As with any rule that reports more, a
  newly reported read above an accepted one in the same declaration takes its ordinal in a baseline:
  the accepted read is reported as new, and the new one is hidden until the baseline is reviewed.
  Review that declaration's findings before regenerating it.

  Still not read as the global: a cast of a local not named like a global, or of `this`, and a
  global object's name after the first segment, such as `settings.window.process.env`. A local named like a global object is still
  read as the global (bug 0305).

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

- 14137a6: **Fix: `isStrictFamily` and `resolveFlag` are on the `@nielspeter/eess-ts` barrel again.**

  `0.5.0` removed them while keeping `STRICT_FAMILY_SIZE` and the
  `StrictFamilyFlag` type, which come from the same module. That left the published
  surface able to name a strict-family flag and count the family, and unable to
  test whether a key belongs to it or resolve one against compiler options.

  If your rule file imports either, `0.5.0` does not fail to type-check — it fails
  to **load**, because ESM resolves named imports up front:

  ```
  SyntaxError: The requested module '@nielspeter/eess-ts'
  does not provide an export named 'isStrictFamily'
  ```

  Upgrade to this version and the import works again, unchanged:

  ```ts
  import { isStrictFamily, resolveFlag, STRICT_FAMILY_SIZE } from '@nielspeter/eess-ts'
  ```

  Nothing else moved, and no other symbol removed in `0.5.0` is affected — the
  `0.5` migration guide now lists all of them by name so you can check your own
  imports against it.

- Updated dependencies [bc38ee1]
  - @nielspeter/eess@0.5.1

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

- 725281f: **Breaking** — the published barrels stop re-exporting 37 internal helpers.

  These were on the entry point but were never API: nothing outside their own
  package's `src/` referenced them, no `docs/` page or README taught them, and every
  test that used one reached past the barrel into the source module already. Measured
  before the change: 253 of 664 exported symbols appeared in no documentation at all,
  and these 37 were the subset that no reader could have found and no consumer could
  have learned to use.

  `eess-mermaid` loses the free predicate/condition functions — `haveNameMatching`,
  `areAbstract`, `notDependOnStereotype` and the rest of that block. The documented
  surface is the fluent builder that wraps every one of them
  (`classes(d).that().areAbstract()`), per ADR-003; the free functions were the
  plumbing behind it. Names like `haveNameMatching` looked documented only because
  `docs/classes.md` and `docs/api-reference.md` are the **TypeScript** dialect's pages
  and the names collide.

  `eess-ts` loses glob-evaluator, disk-set, project-registration and diagnosis
  internals. `eess-md` loses nothing (`presentExternalRoots` was removed and then
  restored — see below).

  Kept deliberately, because "unreferenced in this repo" is not the same as
  "accidental" for a library: `taskItems()` and `TaskItemRuleBuilder` are a builder
  entry point exactly like `docs()` and `links()`, `RowMatchOptions` is a **required**
  argument to `rows()`, and `parseClassDiagram` throws the already-documented
  `MermaidUnitParseError`. Seven more went back on the barrel because removing them
  turned them from undocumented API into dead code, which is a different decision than
  this one — they stay visible as undocumented surface in `check:docs-code` rather
  than being quietly deleted.

  `eess-crossvalidate` is named here because it peer-depends on all three dialects.
  It imports none of the removed symbols and needs no change — but a consumer reading
  its changelog should see the break named, not "Updated dependencies" (bug 0185).

  ## Removed with no replacement — the full list

  These 37 are dialect-local. They were never kernel symbols, so
  `@nielspeter/eess/internal` does **not** have them and no import path reaches them any
  more. If you used one, the fluent builder is the supported route.

  **`@nielspeter/eess-ts` (19)** — FAULT_ADVICE, ON_DISK_ADVICE, buildDiskSet, collectCalls, collectObjectLiteralFunctions, diagnoseGlob, emptyProjectAdvice, fromObjectLiteralFunction, globSitesOf, isDeadGlobTree, isDeadSite, isStrictFamily, isTypeOnlyReExport, loadedNothing, registerProjectRoots, registerRootCompilerOptions, resolveFlag, splitGlobArgs, verbatimModuleSyntaxFor

  **`@nielspeter/eess-mermaid` (18)** — areAbstract, conditionHaveStereotype, dependOn, extendClass, extendName, haveAtLeastOneMethod, haveMemberNamed, haveMethodNamed, haveNameEndingWith, haveNameMatching, haveNameStartingWith, haveNoMembers, notDependOn, notDependOnStereotype, notExist, notExtendStereotype, notHaveStereotype, predicateHaveStereotype

  The mermaid list is the free predicate/condition block in full. Every one is available
  as a builder method (`classes(d).that().areAbstract()`, `.should().notHaveStereotype(x)`)
  — that is the documented surface per ADR-003, and it is unchanged.

  Two eess-ts entries are worth calling out because their siblings survived:
  `collectCalls` went while `fromCallExpression` from the same module stayed, and
  `fromObjectLiteralFunction` went while `fromFunctionDeclaration` and
  `fromMethodDeclaration` stayed. In both cases the survivor is reachable from a
  documented path and the removed one was not.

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

- 0a10e1f: **Breaking for baselines only:** `smells.duplicateBodies()` now reports one
  finding per CLUSTER of mutually-similar bodies instead of one per pair. A
  two-member cluster keeps the message and identity it already had, so most
  baselines are untouched; a group of three or more collapses into a single
  finding with a new `duplicate-cluster::` identity, and those entries need
  regenerating. Nothing is dropped and no score changed — this is what the
  detector says, not what it scores.

  Measured on a ~5,600-file production monorepo: **4,770 pair findings became
  407** — an 11.7x reduction. The old output had more findings than the 3,810
  bodies that produced them, because N mutually-similar bodies carry one
  observation and emit N^2/2 lines of it. The eight largest groups alone were 49%
  of the output; one group of 89 emitted 398 lines; the worst single function was
  named 29 times. On this repo, 220 became 93.

  **Findings now say what varies.** A percentage cannot distinguish "one call
  target differs" from "every property name differs", and those are opposite
  verdicts:

  ```
  isExcludedByComment (core) is 100% similar to isExcludedByComment (ts)
    — identical text: a literal copy
  assertHomogeneous   (core) is 100% similar to assertHomogeneous   (ts)
    — 1 varying axis: '...Matcher functions...' -> '...TypeMatcher functions...'
  functionContain is 85% similar to haveOnlyReadonlyProperties
    — 12 varying axes: fn -> element, ArchFunction -> PropertyBearingNode, +9 more
  ```

  A systematic rename counts as ONE axis however many times it occurs, because it
  is one decision to evaluate. Reported, never filtered on: measured, the bucket
  that is mostly convergent idiom carries a median of 6 axes against 4 for the
  rest, which is real information and not a classifier.

  **Findings are ordered by how likely they are to be worth acting on** — a copy
  of one function into another file first. The detector ignores identifiers by
  design (that is what makes it a type-2 clone score) and was also ignoring the
  declaration's own name, where the evidence was. Bucketed over that corpus:
  different-file-same-name is 14% of findings and is where the real copies are;
  different-file-different-name is 56% and is mostly shared idiom. A ranking, not
  a filter — dropping either bucket loses real duplication.

  New public API on `@nielspeter/eess-ts`: `variationBetween`, and the types
  `Variation` and `VariationAxis`. `Fingerprint` gains a `texts` field, parallel to
  `kinds`; `computeSimilarity` does not read it and must not.

- bef0ebd: **Breaking: which file a duplicate finding is reported at no longer depends on
  the filesystem.**

  Marked breaking on purpose. An inline `// eess-exclude` you committed against a duplicate can stop
  suppressing after this upgrade, with no change on your side — a green build goes
  red. That the old location was never durable is the defect being fixed, not a
  reason to ship the change quietly as a patch.

  A duplicate concerns several bodies and is reported at one of them. That location
  is where you put `// eess-exclude`. It was whichever member the source walk
  reached first — so the same duplicate could report at `a.ts` on your machine and
  `b.ts` in CI, and a waiver committed against the first would silently stop
  suppressing.

  The identity beside it was already sorted for exactly this reason. The location
  now uses the same ordering, by path then line.

  Baselines are unaffected: the identity has not changed. What can change is the
  `file`, `line` and `element` printed for a duplicate whose members were
  previously reported in a different order — and if you have an inline waiver that
  was working, it was working against a location that could have moved anyway.

  Five smaller things move with it, all of them the same defect further down the
  same finding, and all of them output you may be reading or diffing:
  - A cluster finding lists the members it shows in path-then-line order rather
    than walk order. `+N more` elides the rest, so which member you never saw used
    to be the filesystem's choice.
  - The varying axes quoted as evidence come from a pair chosen the same way, and
    the `from -> to` direction follows the members rather than the walk — for pair
    findings as well as clusters. The same finding could read `'x' -> 'y'` locally
    and `'y' -> 'x'` in CI.
  - `.groupByFolder()` groups by the folder a finding is REPORTED in. It grouped by
    the walk-order endpoint, which stopped agreeing with the reported location once
    the anchor moved.
  - **The order findings are reported in** is now deterministic. Duplicate findings
    are ranked into four buckets and the sort is stable, so equal-ranked findings —
    the overwhelming majority — kept whatever order the filesystem produced. They
    now tie-break on the anchor path.
  - Folder names are compared directly rather than with `localeCompare`, whose
    result depends on the runtime's ICU build and default locale. Same reason: a
    report should read the same on two machines.

  If you diff eess-ts output between runs or machines, expect this release to be
  the last one where those diffs are noise.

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

- 8ab50f5: **New rule:** `preset/agent/no-verdict-outside-rules` on `agentGuardrails`,
  behind `noVerdictOutsideRules` (default **off**).

  A module that is not a rule file, a test, or a file you name in the companion
  `ruleFiles` option must not import eess as a value — only `import type` — and
  must not call `finishPreset` / `reportViolations` / `throwIfViolations`.

  **Why.** A consuming project shipped four corpus gates as hand-rolled loops,
  importing eess's types and its printer and never a `RuleBuilder`. Three went
  inert in one week and each printed green. `ADR-014` makes an evidence-free
  verdict unrepresentable at every seam eess owns, and names honestly what it
  cannot reach: a caller who sums receipts by hand, and one who never calls an
  emitter at all. This rule is what reaches those two.

  **The flag defaults off, so the upgrade is silent** — no adopter reds on
  install. A dogfooder running every flag must add this one. Turn it off again
  with `overrides: { 'preset/agent/no-verdict-outside-rules': 'off' }`.

  **Expect a first red on your own preset modules.** A module that builds rules
  imports `dispatchRule` at runtime, so it trips this rule until you name it in
  `ruleFiles` — correct, because a preset module is a verdict file by definition.

  `ruleFiles` **extends** the default `['**/*.rules.ts', '**/*.test.ts', '**/*.spec.ts']`
  rather than replacing it, and an entry matching no file is reported as
  `preset/agent/rule-files-matches-nothing` so the list cannot rot in silence.
  Its globs behave as they do everywhere else in `eess-ts`: an unanchored
  `scripts/**` is matched against the path relative to your tsconfig root, and the
  dead-entry check derives that the same way the rule does rather than deciding it
  separately.

  **What it does not reach**, stated because an unstated ceiling reads as
  coverage: nothing inside a rule file; no `.mjs` script outside your `tsconfig`;
  a dynamic import destructured under a new name
  (`const { finishPreset: done } = await import(…)`), though a static renamed
  import is caught; and no equivalent for adopters without `eess-ts` — there is no
  AST engine to build one on, and for them the kernel contract is the whole
  protection.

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

- e72c061: `haveNoUnusedExports()` anchors a finding about a re-exported name on the barrel's own export line

  A barrel's finding named the barrel as `file` and took `line` from the declaring node in the
  _other_ file, so a one-line `index.ts` reported its re-export at line 5 — a line that exists
  only in `lib.ts`. The code frame pointed at nothing and an `// eess-exclude` on the barrel's real
  line did not apply. The finding now carries the line of the `export { name } from` specifier,
  the `export * as name from` statement, or the `export *` statement that forwards the name. An
  own declaration keeps the line it always had. The verdict is unchanged; only the location moves
  (bug 0265). Baseline hashes do not include the line, so no baseline entry changes.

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

- c03d856: **A misconfigured rule file no longer renders as a crash.**

  `ArchConfigError` was added so that a rule author who mistyped an argument would
  see something different from an unhandled failure. It shipped with 17 throw
  sites and nothing reading it: every one landed in the same generic branch as a
  syntax error or a missing dependency, which is the surface it was introduced to
  fix.

  The CLI now branches on it. A configuration fault names **what** was
  misconfigured — `havePropertyNamed`, `requireGraphQL`, `workspace` — points at
  the call rather than the file, and says plainly that editing the code under test
  cannot clear it. The generic path is unchanged and still refuses to guess a
  cause, which is why the two are worth telling apart.

  It also surfaces `cause`, which nothing rendered before. That is the only thing
  separating "the graphql package is not installed" from "it is installed but
  failed to load" — the same distinction the loader's own code takes care to
  preserve and which was being dropped on the way to the reader.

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

- 725281f: Body-analysis rules now see two function shapes they previously missed.

  `eval` in a concise arrow body (`() => eval(x)`) or in a function expression
  (`const a = function () { … }`) passed the `recommended` floor — the preset
  described as "the universal safety floor every consumer gets". Two causes: both
  match paths walked descendants only, so a concise arrow's body (which _is_ the
  expression) was never tested; and a `VariableDeclaration` with a
  `FunctionExpression` initializer was collected by nothing.

  Affects every body-analysis rule, not only `no-eval` — the traversal fix is
  shared. `fromArrowVariableDeclaration` is renamed `fromFunctionInitializerDeclaration`
  and kept as a `@deprecated` alias.

- bb211c6: **Fixed: `smells.duplicateBodies()` reported two functions that share no
  identifier or literal at all.**

  The detector had two fast rejections before scoring and both measured each body
  on its own — plan 0103's `minDistinctVocabulary` asks "does this body carry
  enough vocabulary to be evidence?". Nothing asked the pairwise question, "do
  these two carry any of the _same_ vocabulary?", and `computeSimilarity` cannot
  answer it: it scores syntax kinds only, which is what makes it a type-2 clone
  score that survives renaming.

  So a pair could reach 100% on shape with an empty vocabulary intersection. The
  shipped instance in this repo was a rule builder's `asDeclared()` against a
  smell detector's `scope()` — two functions that each gather six of their own
  fields into a record, with not one name in common. "Extract the shared logic
  into one function" named something that did not exist.

  A pair is now rejected when both bodies have vocabulary and share none of it.
  `=== 0`, not a threshold: measured across all 89 pairs this repo produces, two
  share nothing, none share one or two, and the nearest real finding shares four.
  The rejection defers to `minDistinctVocabulary` when either body has no
  vocabulary at all — two bodies that are pure control flow share their entire
  content, and whether that is worth reporting stays the caller's decision.

  For adopters: strictly fewer findings, and only of this shape. No configuration
  changes.

- Updated dependencies [48bf698]
- Updated dependencies [3a68b5c]
- Updated dependencies [8934365]
- Updated dependencies [725281f]
- Updated dependencies [abc5957]
- Updated dependencies [e82c27d]
- Updated dependencies [95bedfb]
- Updated dependencies [725281f]
- Updated dependencies [725281f]
- Updated dependencies [d4e586c]
- Updated dependencies [3c58845]
- Updated dependencies [39517a3]
- Updated dependencies [4fa5e84]
- Updated dependencies [4fa5e84]
- Updated dependencies [99a00d4]
  - @nielspeter/eess@0.5.0

## 0.4.0

> **Upgrading from 0.2.1? Read the 0.3.0 section below as well.**
> 0.3.0 was versioned but **never published to npm** — the last release
> of this package was 0.2.1, so this release carries two minors' worth of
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

- 26f7352: **Breaking (@nielspeter/eess-ts)** — `check` now fails on a rule file that
  contributed **no rules**. 0.x, so a minor signals it, not a 1.0 stability claim.

  It used to print `✓ eess-ts — 0 rules across 1 file · 0 failing` and exit 0. A
  build that was green can now be red — which is the point: it was green over a gate
  that checked nothing. `doctor` already refused the same file with "no rules found
  in the given files"; the two commands now agree.

  **Migration:** if a run starts failing with "contributed no rules", look at what
  that file's default export actually contains. The usual cause is a preset spread
  without `report: 'builders'`:

  ```diff
  -export default [...recommended(p)]
  +export default [...recommended(p, { report: 'builders' })]
  ```

  `...recommended(p)` spreads the preset's _result_, not its builders. On a codebase
  with violations that fails loudly already; **on a clean one it spreads an empty
  array**, so the file exports `[]` and every rule silently disappears. That is the
  case this release turns red.

  If the file is deliberately empty, delete it rather than keeping a rule file that
  enforces nothing.

  **Migrating from `@nielspeter/ts-archunit`?** Its `recommended()` returned builders
  unconditionally and had no `report` option, so the line its own `init` scaffolded is
  exactly the one above. Adding `report: 'builders'` is the whole fix.

- 1593b8e: `crossProject()` is documented, and `crossLayer()` is marked deprecated with a
  successor.

  `crossProject` shipped as a public API with no page, no sidebar entry and no worked
  example — discoverable only from a deprecation callout on the page for the API it
  replaces. It now has [its own page](https://github.com/nielspeter/eess/blob/main/docs/cross-project.md),
  with three examples that compile in CI and a migration table from `crossLayer`.

  `crossLayer()` carries an `@deprecated` tag naming `crossProject()` as its
  successor. Nothing about `crossLayer` changes — it still works, and no API moves.

  **Declared `minor`, not `patch`, and the reason is the tag.** If you lint with
  `@typescript-eslint/no-deprecated`, this reddens your build the moment you upgrade —
  and `patch` is the bump renovate and dependabot auto-merge. It is not a break, so it
  carries no breaking marker; it is a `minor` so the upgrade is a decision.

  **It supersedes `crossLayer` for pairings that are key equality — most of them, not
  all — and it is a rewrite rather than a rename.** The page states the precondition
  and what falls outside it, so you can tell before you start:
  - A key function may return an **array**, which is what lets `haveConsistentExports`
    translate: one file expands into one key per exported symbol, with the pairing
    folded into the key's prefix.
  - A `.mapping(fn)` that is **not** key equality — prefix matching, directory
    nesting, "imports its schema" — has no key encoding. Keep `crossLayer`.
  - `satisfyPairCondition` builds its own violation, including `measured` /
    `metricUnit` for the baseline ratchet. No equivalent. Keep `crossLayer`.
  - A chain of 3+ layers becomes N−1 separate rules.

  Where it does apply, attribution degrades (the composite key lands in the message
  rather than the `element`), unpaired files go from silent to one finding per symbol,
  and **your baseline does not survive** — identity is `rule::element::message` and
  migrating changes all three.

- 7031427: **New:** `crossProject()` / `CrossProjectBuilder` — compare two
  independently-derived key sets within one TypeScript project.

  **Not marked breaking, and the reason is measured.** No published
  `@nielspeter/eess-ts` (`0.1.0`, `0.1.1`, `0.2.0`, `0.2.1`) exports
  `correspondence` or `CorrespondenceBuilder`, or even ships
  `dist/builders/correspondence-builder.js` — so no eess-ts adopter can perform a
  migration, and a `**Breaking**` lead here would head that package's changelog
  with a no-op for every reader of it.

  **If you are migrating from `@nielspeter/ts-archunit`** (the heritage package
  this repo folds in, which does publish `correspondence` at
  `dist/index.d.ts:100`), this is that API renamed. Exactly two symbols move:

  **Migration:** rename the import and the call. The `.side(…).side(…)` chain and
  the behaviour are unchanged — but note the violation `rule:` identity changes
  with the name (`correspondence [a <-> b]` → `crossProject [a <-> b]`), and
  `hashViolation` keys baselines on it, so regenerate any baseline holding these
  findings. `setCorrespondence` and `CorrespondenceResult` keep their names.

  ```diff
  -import { correspondence } from '@nielspeter/eess-ts'
  -correspondence(p).side(routes, byName()).side(handlers, byName()).beComplete().check()
  +import { crossProject } from '@nielspeter/eess-ts'
  +crossProject(p).side(routes, byName()).side(handlers, byName()).beComplete().check()
  ```

  **Why.** The name collided inside the family. `@nielspeter/eess` exports a
  different `correspondence({ left, right })` — a kernel primitive that binds two
  `Selection`s from any loaders — which `@nielspeter/eess-md` re-exports and
  `docs/markdown.md` teaches. Same word, same class name, sibling packages,
  incompatible signatures: a reader who learned `correspondence()` from the
  markdown page and wrote it in an eess-ts rule file got a different API, and
  anyone importing both dialects got a collision.

  `crossProject` matches the `crossLayer` / `CrossLayerBuilder` vocabulary it
  supersedes, so the family now has three distinct names for three distinct
  things: `crossLayer` (deprecated), `crossProject` (two sides, one TS project),
  and the kernel's `correspondence` (two selections, any loaders).

  The kernel's `correspondence` is untouched, and `eess-md` is unaffected.

  Renamed now rather than later because it was never released under the colliding
  name — this is free today and a real migration after the next publish.

- 5c4a3ec: New kernel re-exports closing real standalone-sufficiency gaps — plan 0089 Phase 1.

  **Fixed (0.x — minor signals the addition, not a 1.0 stability claim):** each
  sibling dialect promises to be a complete tool on its own — a user installing
  only one package gets everything they need, with no second, direct
  `@nielspeter/eess` install. A new `family.rules.ts` dogfood gate
  (`check:family`) now asserts this mechanically, and running it against the
  real repo for the first time surfaced genuine gaps in every dialect:
  - **`@nielspeter/eess-mermaid`** was missing `marksAssertsCardinality` — the
    one kernel symbol `conditions/class.ts` used internally that its own
    `core/index.ts` barrel didn't carry.
  - **`@nielspeter/eess-gherkin`** had **zero** kernel re-exports before this
    fix, despite its own `builder.ts` importing `RuleBuilder`, `Condition`,
    `Predicate`, and `ArchViolation` directly. All four are now re-exported.
  - **`@nielspeter/eess-crossvalidate`** — the family's binding tool, and the
    one dialect with no allowlist exception — had none of its 7 flat entry
    files (`mermaid-ts`, `md-ts`, `md-mermaid`, `files`, `md-gherkin`,
    `gherkin-ts`, `md-mermaid-er`) re-exporting the kernel symbols each one
    imports (`correspondence`, `finishPreset`, `ArchViolation`, `Direction`,
    `Selection`, `ElementInfo`, `PresetReportOptions`). Each subpath now
    re-exports exactly what it itself imports.
  - **`@nielspeter/eess-md`** had **zero** kernel re-exports before this fix,
    despite `rules/ledger.ts`/`rules/adr.ts` using `RuleBuilder`, `Predicate`,
    `Condition`, `ConditionContext`, `ArchFix`, `PresetReportOptions`,
    `PresetBaseOptions`, `finishPreset`, `generateCodeFrame`, `not`,
    `dispatchRule`, `validateOverrides` internally. All now re-exported. Also:
    `correspondence`/`CorrespondenceBuilder` — required by this package's own
    README example (`rows()` + `correspondence()`, the flagship way to bind a
    markdown table to code) but never actually re-exported, so that documented
    example did not compile against `@nielspeter/eess-md` alone; found in
    review, fixed the same way.
  - **`@nielspeter/eess-ts`** gained its whole preset-authoring toolkit
    (`reportViolations`, `dispatchRule`, `validateOverrides`,
    `throwIfViolations`, `finishPreset`, `presetConstructsNothingViolation`,
    `RuleSeverity`, `PresetBaseOptions`, `PresetReportOptions`, `ReportMode`,
    `ReportOptions`) at the package root — a convenience, not a gap fix: these
    were already reachable via the `/presets` subpath, and 0088 already
    ratified "root or presets" as satisfying standalone sufficiency for this
    package. No second install was ever required here.

  **Migration:** none needed — every change here is a new, additive re-export.
  Nothing that worked before stops working.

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

- 7031427: `linesOfCode` counts code lines, not span lines — comments and blanks excluded (bug 0170).

  **Breaking (0.x — minor signals it, not a 1.0 stability claim):** `linesOfCode`
  returns substantially smaller numbers, so `maxClassLines`, `maxMethodLines`,
  `maxFunctionLines`, `haveMoreLinesThan` and `haveMoreFunctionLinesThan` all
  report fewer violations at the same threshold. A rule you tuned against the old
  behaviour is now looser than you intended.

  It was `end - start + 1`, which counts documentation as size. That made it
  collide with JSDoc-coverage rules head-on: requiring a doc block on every public
  method drives the same class over its line budget, so satisfying one rule broke
  the other. Measured on eess's own source, **seven of nine oversized classes and
  all four oversized methods were over on comment lines alone** — every one of
  them passes now, and the carve-outs that fact had justified were deleted with it.

  The count is now the distinct lines carrying at least one token. Comments are
  trivia and so are never tokens: they drop out structurally rather than by
  matching comment syntax in text, which was the original docstring's stated
  reason for preferring the span. Blank lines carry no token either. A line
  holding only `}` still counts — this stays a physical-source-lines metric, not
  a statement count.

  **Message and rule text changed.** A line finding now reads `Big has 120 code
lines (max: 100)` rather than `Big has 120 lines (max: 100)` — the old wording
  named a number you could not find by looking at the file — and the three
  conditions' `description` follows it (`have no more than 150 code lines`). If you
  grep build logs for the old phrasing, update the pattern.

  **Your line-metric baseline entries stop suppressing, by design.** Two mechanisms
  land together here. `hashViolation` keys on `rule::subject`, and `rule` is the
  condition's description, so renaming it moves the hash. Independently — and this
  is the one that matters — `maxClassLines`, `maxMethodLines` and
  `maxFunctionLines` now stamp `unit: 'code-lines'`, and the baseline refuses to
  compare a stored measurement against a current one under a different unit
  (bug 0171). An entry accepted under the old span count would otherwise have gone
  on suppressing a ceiling that now means something else.

  So these entries were already dead in this release before the rename; the rename
  does not add a migration, it rides an existing one. Re-run your baseline. The
  message is a red build, not a silent pass — the refusal fails closed.

  **Cost:** the metric reads the AST rather than doing arithmetic on two line
  numbers, so it is not free — but it is indexed **per source file**, so the walk
  is paid once per file rather than once per call. Measured on this repo's own
  source (42 classes across six packages, `node scripts/measure-class-sizes.mjs`):
  a cold pass over every class costs ~170ms in total, the same pass warm costs
  ~0.1ms, and re-measuring an already-indexed class costs ~0.05ms.

  Two consequences. Hoisting `linesOfCode` out of a loop is no longer worth
  doing — the index already does it. And the first measurement of a file is the
  expensive one, so a rule that measures one class in a large file pays for that
  file's whole index.

  **Migration:** re-tune your thresholds downward. As a rough guide, on a densely
  commented codebase the new number lands near a third of the old one — eess's own
  `TerminalBuilder` measures 372 where it used to measure 1218. If you want the
  previous behaviour for one rule, `node.getEndLineNumber() - node.getStartLineNumber() + 1`
  in a custom condition reproduces it exactly.

- 7031427: Presets enforce again when called with no `report` option, and the
  builder-returning form gains an explicit name: `report: 'builders'`.

  **Relative to published `eess-ts`, the default is unchanged** — a preset called
  with no options runs its rules, emits once, and throws if anything failed, as
  ADR-008 states and as `0.2.1` behaves. No adopter action is needed. What is new
  is `report: 'builders'`, which builds the rules and runs none of them, for
  callers who want to run them themselves (pair it with `checkAll()`).

  **Why this changeset exists at all.** Between releases, the default had become
  the builder-returning form — not by decision, but as a side effect of overload
  ordering when `report` was restored "additively". The effect was that the shape
  `docs/getting-started.md` teaches, a bare

  ```ts
  it('enforces layered architecture', () => {
    layeredArchitecture(p, { layers: {…}, strict: true })
  })
  ```

  constructed rules, ran none of them, and **passed unconditionally on any
  codebase, forever**. TypeScript could not catch it: the return value was already
  discarded, so the change was type-invisible at exactly the call site the docs
  prescribe. Every other mode — `'throw'`, `'return'`, `'warn'` — had a name; only
  this one was reachable by saying nothing.

  Naming it restores the default and keeps the capability. All five presets are
  affected: `recommended`, `layeredArchitecture`, `strictBoundaries`,
  `dataLayerIsolation`, `agentGuardrails`.

  Measured: re-introducing the old behaviour now fails **112 tests**. It shipped
  green.

- 7031427: Restores 20 exports the engine copy dropped from `@nielspeter/eess-ts`'s root,
  two more it dropped from the `/presets` subpath, and the clean-run summary line
  its CLI stopped printing.

  **Breaking (@nielspeter/eess-ts)** — two names are gone for real and are not
  coming back in this release: `GlobDiagnosis` and `diagnoseDeadGlobs`, whose
  module (`core/dead-glob.ts`) was deleted rather than merely unexported. A named
  import of either is a link-time error. Everything else listed below is restored,
  so if you hit a missing export that is not one of those two, it is back.

  On the `/presets` subpath: `dispatchRule` and `throwIfViolations`. The first
  version of this changeset audited the root barrel only and told you that anything
  missing other than the two below "is back" — which was false for those two, since
  a named import from `@nielspeter/eess-ts/presets` is a link-time error. Found by
  an adopter review that diffed every subpath rather than just `.`.

  Restored values: `pathUniverse`, `diskSet`, `buildDiskSet`, `globSitesOf`,
  `isDeadGlobTree`, `isDeadSite`, `emptyProjectAdvice`, `loadedNothing`,
  `isTypeOnlyReExport`, `splitGlobArgs`, `validateOverrides`. Restored types:
  `GlobFault`, `OnDisk`, `DiskSet`, `StrictFamilyFlag`, `Matcher`,
  `CollectResult`, `BaselineFilter`, `DiffFilterLike`, `UntestedReason`.

  `StrictFamilyFlag` is the sharpest of them: it lost its `export` keyword at the
  definition site while `isStrictFamily()` and `resolveFlag()` — both exported —
  keep it in their signatures, so the type was unnameable by anyone calling them.

  **`eess-ts check` prints its denominator again.** A clean run had been emitting
  zero bytes, so "20 rules passed" and "no rules loaded" looked identical. It now
  prints `✓ eess-ts — N rules across M files · 0 failing (t)` to stderr on the
  terminal path, as it did before. JSON and GitHub-annotation output on stdout are
  unchanged.

- 7031427: **Breaking for subclasses of `SmellBuilder`:** the class now declares
  `abstract examinedUnits(): number`, which your subclass must implement.

  **If you subclassed the published `SmellBuilder` (0.2.1 or earlier), this is a NEW
  abstract member, not a rename.** Your subclass will stop compiling with _"does not
  implement inherited abstract member `examinedUnits`"_.

  **To migrate: implement `examinedUnits()`.** Return the number of units this
  detector actually looked at — not the number it could have looked at, and not a
  constant. A constant fails `tests/core/evidence-at-every-seam.test.ts`, which
  requires the count to respond to input in both directions.

  `examinedUnits` is the name the rest of the family uses for the ADR-010 evidence
  count, and it is public rather than `protected` because a caller deciding whether
  a rule was inert has to be able to ask: it is what `inertAdvice()` reports and what
  the zero-examined floor reads.

  _An earlier draft of this entry described it as renaming `examinedCount`. That
  member existed only between releases — `grep examinedCount` over the published
  `0.2.1` tarball returns nothing — so "rename the method" was an instruction no
  adopter could follow._

- 6dbc6f4: `workspace()` now resolves per-package facts against each package's own root, not only the alphabetically-first (tie-break-winner) tsconfig's — plan 0148.

  **Fixed (0.x — minor signals the behavior change, not a 1.0 stability claim):**
  - **`workspace()` no longer silently applies one package's compiler options to every package.** `verbatimModuleSyntax` (read by cycle/erasure detection) is now tracked per package. Before this fix, a `beFreeOfCycles()`-style rule could report a real cycle as vanished for a non-primary package, or report a phantom cycle for one that had none — both silent, both wrong, both now corrected.
  - **Project-relative globs now match against each file's own project root**, not only the workspace's tie-break-winner package (or, for `resideInFolder`/`resideInFile`/`havePathMatching`/slice `resolveByDefinition`/`onlyImportFrom`/`notImportFrom`/`dependOn`/`onlyBeImportedVia`, not at all — this was broken for single-tsconfig `project()` callers too). `resideInFolder('src/domain/**')` (no leading `**/`) previously matched nothing, silently; it now matches that folder at each package's own root.

  **Migration:** if a rule using an unanchored, project-relative glob now selects more subjects or reports different violations than before, that's the fix working — the glob was previously matching nothing (or only the wrong package). If "anywhere in the project" was actually intended, anchor the glob with a leading `**/` instead.

### Patch Changes

- 26f7352: `eess-ts check --baseline` / `--changed` no longer fail in silence when a rule file
  reports its own findings — bug 0199.

  A rule file that calls a terminal at module scope prints its violations itself,
  before the CLI ever sees them, so no CLI-side filter can act on that output. With
  `--baseline` in play the result was a red build listing violations the user had
  already accepted, and nothing in the output mentioning the baseline at all.

  Measured against a real `@nielspeter/ts-archunit` baseline: **all 5 entries matched**
  and the build still exited 1 with every one of them printed. The hashes were never
  the problem; the printed output simply never reached the filter.

  The run now reports it as `eess-ts: reporting`, names the baseline **file** (not a
  flag you may have set in `eess-ts.config.ts` and never typed), and gives the remedy:
  move the rules into `export default [rule1, rule2]`, or — if they come from a preset
  — pass `report: 'builders'`.

  **Scope, stated because it is narrower than it sounds.** The notice fires only when
  a CLI-side filter was actually in play (`--baseline` or `--changed`) _and_ the rule
  file really did print something. A plain `eess-ts check` with no filter gets no
  notice, even though the same underlying leak is present — that case shows up as
  findings printed twice, and it is tracked separately, unfixed.

  **Migrating from `@nielspeter/ts-archunit`?** Its presets returned builders and never
  enforced inline, so a rules file carried over verbatim has no `report: 'builders'`
  and will hit this. Baseline files themselves transfer unchanged — same
  `hashVersion`, same `arch-baseline.json`, byte-identical hashing.

- 26f7352: `.check()` at module scope no longer prints its own report when the CLI is
  aggregating — bug 0201.

  `executeCheck` called `writeReport` unconditionally, one line before it threw. So a
  rule file calling a terminal at module scope printed its findings **before**
  `eess-ts check` could see them, and no CLI-side filter could act on that output:
  not `--baseline`, not `--changed`. Measured against a matching baseline, four
  already-accepted violations printed as failures.

  It now honours `callerAggregatesReports`, exactly as `executeWarn` always has.

  **Nothing changes for a `.check()` outside the CLI.** The flag defaults to `false`
  and only `eess-ts check` sets it, so a `.check()` in a test file — where there is no
  aggregator — prints exactly as before. The violations are not lost when it stays
  quiet either: they ride the thrown `ArchRuleError`, which the CLI collects and
  filters.

  **Still open, and this release does not fix it.** A _preset_ called without
  `report: 'builders'` emits through a different path, which this change does not
  touch. Its most visible symptom is that each finding is **printed twice** — once by
  the preset, once by the CLI — and that happens with no flags at all. Under
  `--baseline` or `--changed` the printed copy is additionally unfiltered, and in that
  case `check` now says so; without a filter flag it does not. Tracked separately.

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

- 7031427: `linesOfCode` no longer returns a stale measurement after an in-process edit (bug 0173).

  The per-file line index was cached on a `WeakMap<SourceFile, …>` with no
  invalidation, on the stated reasoning that ts-morph replaces node objects when a
  file's text changes. It does not — a `SourceFile`'s object identity survives an
  edit, which this repo had already measured and written down twice elsewhere.

  The failure was not "returns the previous answer", which would at least be a
  number that once meant something. Positions come from the AST and stay fresh
  while the line table goes stale, so the two were read against each other: a class
  that grew from 5 code lines to 8 measured **6**.

  It bites hardest in the fixture pattern this project's own guidance prescribes —
  `createSourceFile(path, text, { overwrite: true })` — where every case after the
  first measured the first case's file. A rule author tuning thresholds against
  those numbers was tuning against nothing, with no signal that anything was wrong.

  The index now lives beside the other `SourceFile`-keyed caches and follows their
  convention: reachable from `resetProjectCache()`, and an `onModified` listener
  per file that drops it. If you call `linesOfCode` against a project you mutate,
  you no longer need to rebuild the project to get a true answer.

- 6f245b7: A migration guide for `@nielspeter/ts-archunit` users:
  https://github.com/nielspeter/eess/blob/main/docs/migrating-from-ts-archunit.md

  Docs only — nothing in the package changes.

  Most projects change one import line. Four things do change, and the page leads with
  the one that is silent: **a preset call in a rule file needs `report: 'builders'`.**
  ts-archunit's presets returned builders; eess-ts's enforce by default, so
  `export default [...recommended(p)]` spreads the preset's _result_. On a codebase
  with violations that fails loudly. On a clean one it spreads an empty array, and
  every rule disappears.

  The other three: inline `// ts-archunit-exclude` comments are `// eess-exclude` now
  (spread across your whole codebase, so the page gives you the grep);
  `correspondence()` is `crossProject()` — the only two exports that moved; and the
  CLI and config file are renamed.

  **Your baseline transfers unchanged** — same filename, same hash version, verified
  end-to-end rather than assumed.

- d93dc89: A preset enforcing at module scope no longer prints its findings twice — bug 0203.

  `recommended(p)` in a rule file emitted its violations and then threw. Under
  `eess-ts check` the CLI collected the same violations off that throw and reported
  them again: one violation, two blocks, two contradicting counters — **with no flags
  involved**. Measured, 13 violation blocks of which 6 were exact duplicates, under a
  summary line claiming `1 violation`.

  This is what a rule file carried over from `@nielspeter/ts-archunit` produces on the
  first `eess-ts check`, since its `recommended()` took no `report` option at all.

  `deliver()` and `checkAll()` now do what `.check()` already did: enforce, throw, and
  let an aggregating caller do the reporting.

  **Suppression lasts as long as the run, not the process.** Aggregation is declared
  by `eess-ts check` for the duration of its own run and restored afterwards, so a
  preset or a `checkAll()` used **outside** that run — in a test file, or by an
  embedder — prints exactly as before. That scoping is part of this release: the
  declaration used to be a latch nothing reset, which was invisible while only
  `.check()` read it and would have silenced a preset called anywhere later in the
  same process.

  The throw is unchanged in every case — the caller still learns the run failed, and
  the violations still ride the error, which is what the CLI collects and reports.

  **Only the default (throwing) mode.** `report: 'warn'` and `report: 'return'` are
  explicit choices about emission and are untouched — and `'warn'`'s violations do not
  ride a throw, so suppressing them would lose them.

  A consequence worth knowing: because the CLI is now the only thing reporting these
  findings, `--baseline` and `--changed` finally apply to them.

  **Warn-severity findings are unaffected by the suppression.** `checkAll()` throws
  only the error-severity subset, so its warn findings ride no throw — they are still
  written, and `check` says its filters did not reach them. Suppressing them too would
  have deleted them, which an early version of this change did.

  `eess-ts check`'s "this file stopped evaluating" remedy also names
  `report: 'builders'` now. It previously offered only "move its rules into an array
  export", which is a no-op for `export default [...recommended(p)]` — already an
  array export, and still enforcing at module scope because the spread evaluates
  first.

- 7031427: The published README's links work from the published package, and the docs stop teaching deprecated API.

  Two consumer-visible fixes, both found by pointing this package's own doc gates at
  the real repository for the first time (bug 0179).

  **README links.** `README.md` ships in the npm tarball; `../../README.md` and
  `../../docs/agent-integration.md` did not, because `files` is
  `['dist', 'README.md', 'LICENSE']`. Both links resolved to nothing for anyone
  reading the package on npm or in `node_modules` — which is where an agent
  inspecting an installed dependency looks. They are absolute now, and the same
  class of link is repaired in the other four packages' READMEs.

  **Scoped honestly:** this fixes the _relative_ links. The README also carries ten
  `nielspeter.github.io/eess/*` URLs, including the three in its masthead, and those
  currently 404 because no Pages deploy exists — tracked separately, not fixed here.

  **Deprecated API in the documentation.** The docs presented eight deprecated
  methods as the primary spelling, in "Available Conditions" tables rather than in a
  migration note: `notImportFromCondition`, `notImportFromConditionWithOptions`,
  `shouldExtend`, `shouldImplement`, `shouldHaveMethodNamed`,
  `conditionHaveNameMatching`, `shouldResideInFile` and `shouldResideInFolder`. Each
  is `@deprecated` in this package's own source, pointing at the replacement to use
  after `.should()`. The docs now name the replacements. No API changed — if you
  copied an example, your code still works, and the deprecation notice tells you what
  to move to.

- 5b318d1: `eess-ts check` no longer stays silent when a rule-level `.warn()` leaks past your
  filters — bug 0207.

  A `.warn()`'s advisory violations ride no throw, so the CLI never collects them and
  neither `--baseline` nor `--changed` can reach them. `check` is supposed to say so.
  It did not: the emitter writes through a different path from the other two, so the
  run's leak detector never saw the output and the notice stayed silent.

  Measured: a live `.warn()` beside a throwing `.check()` under `--baseline` printed
  its findings unfiltered while the run reported nothing unusual.

  Nothing about what is printed changes — only whether the run tells you those lines
  bypassed your filters.

- Updated dependencies [7031427]
- Updated dependencies [7031427]
- Updated dependencies [26f7352]
- Updated dependencies [7031427]
  - @nielspeter/eess@0.4.0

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

### Patch Changes

- Updated dependencies [928ce4a]
  - @nielspeter/eess@0.3.0

## 0.2.1

### Patch Changes

- 45f0f33: Load `eess-ts.config.ts` through jiti so the CLI works in CommonJS-default
  projects. `eess-ts init` scaffolds an ESM-syntax config; in a project whose
  `package.json` declares `"type": "commonjs"` (what `npm init -y` writes), the
  very first `eess-ts check` crashed with "Cannot use import statement outside a
  module". Fixes bug 0074.
- Updated dependencies
  - @nielspeter/eess@0.2.1

## 0.2.0

### Minor Changes

- 2f219de: Catch eess-ts up to ts-archunit 0.17.0 (plan 0071):
  - **`recommended(p)` and `agentGuardrails(p, { src })` presets** — the universal safety floor and the AI-agent-mistakes bundle, in eess's eager ADR-008 form (return `ArchViolation[]`, honour `report`/`format`/`overrides`).
  - **`explain --format agent`** — emits an imperative, sentinel-wrapped rules block for an AI agent's system prompt, built from a new `imperative` field on rule metadata (kernel).
  - **`tsconfig(p).requires(spec)`** — a Tier-1 config-assertion rule asserting resolved TypeScript compiler options (strict-family resolution, enum-by-name rendering).
  - **`eess-ts init`** — scaffolds a working setup (`arch.rules.ts` with the floor preset expanded as editable builders, `eess-ts.config.ts`, npm scripts); `--preset recommended|agent-guardrails`, `--dry-run`, `--force`, `--no-baseline`.

  Kernel: `RuleMetadata`/`RuleDescription` gain an optional `imperative` field; `dispatchRule` accepts full metadata (backward-compatible with the bare-id form).

### Patch Changes

- Updated dependencies [2f219de]
  - @nielspeter/eess@0.2.0

## 0.1.1

### Patch Changes

- Verify the tokenless release pipeline (OIDC trusted publishing + provenance) end-to-end. No API changes.
- Updated dependencies
  - @nielspeter/eess@0.1.1
