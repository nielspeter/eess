# @nielspeter/eess-binding

## 1.7.0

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

- 1bfb1d3: **`extend` keeps the classes under a base.** `classes(p).that().extend("app.db.Model")` selects each class that has `app.db.Model` as a base, directly or through another class, whatever name a file gives it, and never the class itself. It takes one name or more:

  ```python
  classes(p).that().extend("app.db.Model").and_().do_not_reside_in("app/models/**")
  .should().not_exist()
  .rule(id="models/at-home", because="a migration is written from one folder")
  ```

  A base that cannot be followed fails the rule where the class it leads to might be the one you name: `Base = automap_base()` is a value, and no source says which class it is. That is said once, where the value is bound, with how many classes wait on it, two of them by name, and what to do: name `app.db.Base` too, or leave those classes out. A value that your class itself stands under is no question: `extend("app.db.Timestamped")` asks nothing of the `Base` in `class Timestamped(Base)`.

  Where the name is a package's or Python's, what lies between is followed too: `extend("enum.Enum")` finds `class Status(models.TextChoices)` where Django is installed, and `extend("Exception")` finds `class Refused(ValueError)`. What Python's builtin and compiled classes extend is asked of the interpreter that runs the rules, once in a run and only for a rule with `extend`. A package that is not installed is one finding, which says so. `extend("object")` is refused.

  With the packages installed, `have_type_hints()` no longer asks a hint of the members of an enumeration that a package defines, such as Django's `TextChoices`.

  A name that names nothing fails the rule, and so do a module and a function; `expect_missing("vendor.Base")` declares a class of a package that no environment installs.

- 4ac8372: **`have_type_hints()` takes the names of enumerations that are not installed.** The members of an enumeration have no type hint, and a type checker refuses one there. For a class of a package, `TextChoices` of Django for one, eess-py reads the package. Where the rules run without it, each such member was found. The rule can now name the class:

  ```python
  variables(p).that().are_class_fields().should().have_type_hints(enumerations=["django.db.models.TextChoices"])
  ```

  The members of every class under it are not asked, and the run says for how many of them it takes the rule at its word. A name that a call gives is still found, but for `enum.auto()` and `enum.member()`.

  The name itself is checked. Where its package is installed, a class that does not extend `enum.Enum` fails the rule. So do a class of your own project, a name that no file imports, and one that an installed package does not have. Where the package is not installed, a wrong name cannot be told: run the rule once where it is.

  `StrEnum` of `strenum` and of `backports.strenum` needs no name: the fallback under `if sys.version_info >= (3, 11)` is no longer red.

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

- 81113a0: **The first rule of a run is faster where files import with `*`.** For each name that a file took by a `*` import, eess-py asked again which modules that import may take. It asks once for each file now. On a large Django application the first rule of a run takes 2.7 s of processor time instead of 5.5 s. Where few files import with `*`, the time stays about as it was. No verdict changes.

## 1.6.0

### Minor Changes

- 867a4a1: **Findings can go quiet, where a class's body gives a name of its own that the module has too** (bug 1233). Both kinds were wrong:
  - **A call, a read or a decorator is no longer taken for the module's import.** With `from subprocess import run` at the top, and a `def run` in a class whose body then writes `run()` or `@run`, `not_call("subprocess.run")`, `not_read("subprocess.run")` and `have_decorator("subprocess.run")` reported it. Python calls the class's own.
  - **`have_type_hints()` asks no hint of an enumeration's members** where the enumeration's base is defined in a class's body or in a function. It asked for one, which a type checker refuses.

  **A check that was green can turn red**, for the same reason. The field `BLUE` here passed `have_type_hints()`, for the base was read as the module's enumeration:

  ```python
  class Colour(enum.Enum):
      RED = 1


  class Other:
      class Colour:
          pass

      class Of(Colour):  # the plain class above
          BLUE = 2
  ```

  So can a rule on a class that another class's body defines. `not_read("app.c.Outer.Inner")`, `not_call("app.c.Outer.Inner")` and `have_decorator("app.c.Outer.helper")` now find where `Outer`'s own body reads `Inner` or `Inner.limit`, calls `Inner()` or writes `@helper`. They found it only where `Outer.Inner` was written out. A rule on `app.c.Outer` itself does not: that body never names `Outer`.

  **Who is affected:** a project with a class whose body defines, assigns or imports a name that the module has too, and reads it further down in that body. Methods read the module's name, as before.

  **What to do:** nothing for the findings that are gone. An `.excluding()` that you wrote for one of them is named as unused, and can go. Where one is gone that you did not expect, look for a statement in the class's body, above the line, that gives the name.

  The reason: a class's body reads its own name once it has bound it, and the module's only until then. eess-py always read the module's. Where the class binds the name only under a condition, or may unbind it again (`del run`, `except KeyError as run:`), it may be either from there on. What the module imports by the name is reported as before; of a class or a function that the module defines, a rule that names it (`not_call`, `not_read`, `have_decorator`) now says that it is not known.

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

- c995030: **A rule of eess-py's can ask what a call is given.** `satisfy()` takes a predicate or a condition of yours on `calls` too. Your function is handed a `Call`, whose `arguments` are what the file writes, in its order: each has a `name` (its keyword), a `kind` (`positional`, `keyword`, `var-positional`, `var-keyword`) and a `value`, the text of the expression.

  ```python
  def says_check(call: Call) -> bool:
      return any(argument.name == "check" for argument in call.arguments)

  calls(p).that().call("subprocess.run").should().satisfy(define_condition("say `check=`", each(says_check, "does not say `check=`")))
  ```

  Which function a call is of stays `.call()`'s to say, for it follows the file's imports: `Call` has no name to compare. A value is text, and what a name holds is not looked up. Where a `**` hides what you ask for, raise `CannotJudge("why")`, and the rule fails there.

  Nothing that was judged before is judged otherwise. The page shows two such rules, run: [What a call is given](https://github.com/NielsPeter/eess/blob/main/docs/python.md#what-a-call-is-given).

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

- 86a658d: **A check that was green can turn red: `have_type_hints()` over a class whose base may be one of two classes, where one is an enumeration and the other is not.** The members of an enumeration are asked no hint. eess-py took the class for one where either of the two was, so a plain class's fields passed without their hints:

  ```python
  if sys.platform == "win32":
      class Kind(enum.Enum): ...
  else:
      class Kind: ...


  class Order(Kind):
      size = 1  # asked for its hint now
  ```

  **Who is affected:** a project that defines a class twice under one name, once as an enumeration, and has another class extend it. Of 185 open-source applications none has it: their 209,251 findings are the same.

  **What to do:** give the field its hint, or give the two classes two names. An import beside a class of the same name is read as before: the import is what the name is, but where a `try` says that it may fail.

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

- 6555921: **A rule of eess-py's can be about classes.** `classes(p)` is each `class` statement of your files, one in another class or in a function too. Its filters are `reside_in`, `do_not_reside_in` and `have_name_matching`, and `not_exist()` says that none is left:

  ```python
  classes(p).that().have_name_matching(pattern("Repository$")).and_().do_not_reside_in("app/repositories/**")
  .should().not_exist()
  .rule(id="repositories/at-home", because="a repository is looked for in one folder")
  ```

  The pattern is asked of the class's own name, `Meta` of `Order.Meta`. A finding, a waiver and a baseline name a class as Python does, `Order.Meta`, so `.excluding("Order.Meta")` leaves `Order` asked. A decorated class is found at its first decorator, and waived there or at its `class`.

  A pattern that fits no class passes, for the rule is that none is left. Where some class must have such a name, a second rule says so: `classes(p).that().have_name_matching(pattern("Repository$")).should().expect_non_empty()`. What makes a class without a `class` statement, `type("Row", (), {})` or `namedtuple(…)`, is a call, and not one of these.

  Nothing that was judged before is judged otherwise.

- de186da: **A check that was green can turn red: a module that `pytest_plugins` names is an import** (bug 0775). pytest imports each module that a `conftest.py`, a test module or a plugin names there, and eess-py saw none of them. So `not_import(files("shop/**"))` over `billing/` passed a `billing/tests/conftest.py` with

  ```python
  pytest_plugins = ["shop.fixtures"]
  ```

  It fails now, at that line, and so do `only_import` and `be_free_of_cycles`. One text (`"shop.fixtures,shop.db"`) is read, and a list or a tuple of texts. pytest's own short names are its own modules: `"pytester"` is `_pytest.pytester`, third-party. A list of which any part is computed is passed over whole, as every import by a computed name is.

  **Who is affected:** 23 of 314 real projects say `pytest_plugins`. `git grep -n pytest_plugins` finds yours. Of the 14 we could judge as they lie, 11 get new findings: 5 from a rule that forbids their own test folders, and 7 a name that is "not known" because its package is not installed or its source folder is not given.

  **What may be "not known":** a name that is no module's but one that an installed plugin registers with pytest, such as `helpers_namespace`. Take it out of the list, for pytest loads every installed plugin by itself. If your project turns that off (`PYTEST_DISABLE_PLUGIN_AUTOLOAD` or `--disable-plugin-autoload`), write the plugin's module in its place. To a rule against cycles these are imports made later, so `ignoring="deferred-imports"` leaves them out.

- 41e82ff: **A check that was green can turn red: each place in a glob's braces must match a file** (bug 1241). Where the folder is `app/domain`, `reside_in("app/{domian,legacy}/**")` judged `app/legacy` alone and said nothing. `not_import(files("app/{infar,legacy}/**"))` passed every import of `app/infra`. Both fail now, and say which place it is:

  ```
  this rule's "app/domian/**", from the braces of reside_in("app/{domian,legacy}/**"), matches no file, so it selects nothing — no file under the project's root has such a path: a segment is misspelt, or names what is not there; near it is `app/domain`
  ```

  A glob of which no place matches a file failed before, and fails with the same words. No waiver applies to the finding.

  **Who is affected:** a rule with braces in `reside_in`, or in `files(…)` that `not_import` forbids, of which one place is misspelt, or is not there in your project. Correct it, or take it out of the braces; where one name is left, write that name without braces: `reside_in("app/legacy/**")`. Where a folder may be missing in one of the projects that share the rule, write the group, `reside_in("@(src|lib)/**")`: a name that is misspelt in it is then not told. Of two real projects one writes braces: 23 times, with 206 places, and each matches a file. The first run after the upgrade names yours, if you have one.

  **What stays green:** a place that is not there in `do_not_reside_in`, in the project's `ignore` or in `files(…)` that `only_import` allows; the ending of a file, `*.{py,pyi}`, which is whichever there is; two braces of which one pair is not there, as `app/{api,web}/{views,forms}.py` with no `app/web/forms.py`; and a rule of `.should().not_exist()` or `.expect_empty()`, which is told nothing of a folder that is not there, in braces as without.

- ae1e882: **A finding that goes quiet: a glob of `ignore` may match only Python that eess-py does not read** (bug 0931): notebooks, Cython sources (`.pyx`), `.pyw` files, and scripts with no suffix whose first line names Python. `ignore=["nb/**"]` over a folder of notebooks failed every rule with "matches no file, so it leaves nothing out"; now it is taken, and the run says how many files it left out. No waiver held that finding back, so if your rules pass today you have no such glob. If one of them fails with those words, read the first line under the summary after the upgrade: it names each `ignore` glob with its count.

  **eess-py names the Python it does not read.** It reads `.py` files alone, and nothing said so. A rule passed over a notebook, a Cython source (`.pyx`), a `.pyw` file and a script with no suffix whose first line names Python, such as `bin/run` with `#!/usr/bin/env python3`. The first note of a run names them now, and `left_out` lists each:

  ```
  read 412 Python files under `.`; not read, for eess-py reads only `.py` files: 2 notebooks (`docs/a.ipynb`, `docs/b.ipynb`), 1 script whose first line names Python (`bin/run`)
  ```

  They are still not judged. To have one judged, give it a name that ends in `.py`, or keep its code in a module that it imports. Of 314 real projects 79 have such a file. In the others the note is as it was. A file with no suffix that cannot be read is named with them, for it may be such a script.

  **A check that was green can turn red.** Who is affected: a rule whose glob matches such files and no `.py` file, and which says that something is not there, as `calls(p).that().reside_in("bin/*").and_().call("os.system").should().not_exist()` over a folder of such scripts. It passed, having read none of them. It fails now and names a file that its glob matches. If you meant `.py` files alone, end the glob in `.py`: that clears a rule of `.should().not_exist()`. In `reside_in` of another rule, in `do_not_reside_in` and in `files(…)` such a glob failed before and still fails: correct it or take it out.

## 1.5.0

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

## 1.4.0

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

## 1.3.0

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

## 1.2.0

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

- ec417c4: `eess baseline` counts entries in the `(+, −)` it prints, as the numbers around its arrow do. Before, it counted each text of a file once, however many entries held it. So a new finding of a text the file already held was written into the baseline as `Baseline updated: 1 → 2 entries (+0, −0)`, with no word that the file now accepts it, and two of a file's three findings mended read `4 → 2 entries (+0, −0)`. They now read `(+1, −0). The +1 are findings this file now accepts that it did not before.` and `(+0, −2)`. Read the `+` before you commit a baseline written again: if you committed one after 1.0.0 printed `+0` beside an arrow that went up, it took in that many findings. `eess check --baseline` was right throughout and failed on the new finding. `eess-ts baseline` does not change.
- 1e72719: `eess baseline` no longer writes a path of your machine into a baseline. Outside a git repository, a baseline kept in a subfolder of the project (`--output tools/baseline.json`) held each finding's file as an absolute path, so the same project in another folder matched none of its entries and reported every accepted finding as new, and `git init` alone changed every entry. The baseline's root is now, where no repository or workspace is above the baseline, the nearest folder that holds the project's `pyproject.toml`, `setup.py` or `setup.cfg`: each file is written from there, the project copied elsewhere still matches, and `git init` in the project's folder moves no entry.

  Where the root does not hold a file the rules found, whatever the root was found by, the baseline is refused by the name `baseline-root-holds-not-every-file`, with the root it took and what to do, and nothing is written; before, it was written with your machine's paths and `eess baseline` exited 0. That is so inside a repository too: a `project()` that names a folder outside the repository, or a baseline under a nested `.git`, is refused where it was written. A file spelled through another folder (`tools/../app/m.py`), with `./`, a doubled `/` or a trailing one is read as the file it names before it is tested, written and known: it is one text with its plain spelling. A file spelled plainly, which is every file eess-py reports, is known by the hash 1.0.0 gave it.

  A baseline inside a repository is written exactly as before where the repository holds every file found, and `eess check --baseline` reads every baseline 1.0.0 wrote as it did: the root a file records is read first. Outside a repository, the next `eess baseline` of a baseline that lies in a subfolder, or under a `package.json` further up than the project's own file, writes new entries once (`No entry survived`). `eess-ts baseline` and `withBaseline()` do not change.

- e4d7370: `--format github` names a file from the repository's folder, in every dialect's command line. In a GitHub Actions run a project in a subfolder of its repository, checked from its own folder, got annotations with `file=` written from that folder, which GitHub showed on no file. The path is now written from `GITHUB_WORKSPACE` where it is set and holds the file, so the annotation is shown on the pull request's file. Where the variable is not set, or does not hold the file, the path is from the folder the command runs in, as before; `formatViolationsGitHub()` called by your own code is unchanged. Two limits: a checkout that is not at the workspace (`actions/checkout` with a `path`) gets paths that begin with that `path`, and a Windows runner, whose workspace is a path of a drive, keeps the path from the working folder. GitHub's pages do not say what `file=` is read from, so this is inferred, and a step of this repository's own CI holds it.
- 35dcd1a: The kernel's `rule` operation answers a correspondence with its context (plan 1075), in the engine: for
  a host that keeps a rule as the steps it was written with. Such a request holds the rule's steps and
  asks for its context together, and is answered as every dialect's engine answers one: the receipt
  before the filters, and the rule as the kernel's `terminal` takes it, its exclusions among it. A
  finding of the kernel's own is said in the words of the request's host.

  Nothing changes for a rule written in TypeScript: its request has no steps, asks for no context and
  names no host, and is answered as before.

- 45c886a: `haveTableRowsSatisfying` (Python: `have_table_rows_satisfying`) with a `row` function of your own: two faults mended (bugs 1111 and 1112).

  **A check that was green can turn red, though you changed nothing.** A `row` function that answered anything but a list made every row pass: `false`, `true`, `null`, a text, an object, and in JavaScript a number or nothing at all (a function that ends without a `return`), in Python `False`, `True`, `None`, a text or a dict. The rule examined its documents, found nothing and was green, whatever the rows held. Who is affected: a rule file in Python or JavaScript whose `row` answers so, most likely one written as a test that answers true or false, as the function given to `each()` does. In TypeScript the compiler refuses these answers unless the value is typed `any`. The rule is now refused, naming what was answered, of which row, and what to answer:

  ```
  eess-native declined rule "…" (value-not-data): have_table_rows_satisfying()'s `row` answered `False` for row 1 of the table in notes/001.md. It answers a list of texts, one for each fault of the row, and an empty list for a row that is as it should be. An answer of another kind is not read as no fault, since the row would pass without having been judged: correct the function.
  ```

  What to write: `row` answers a list of texts, one for each thing wrong with the row, and `[]` for a row that is as it should be (in Python a tuple does too). That has not changed: `[]` is still a good row, and each text is still a finding at the row. A list that holds anything but texts (`[1]`, `[null]`) is refused too; before, each such member became a finding whose message was the value written out, so that rule was already red. The engine before 1.0 threw a `TypeError` for an answer that was no list. In Python a `row` that answers a number is refused as before, by `author-function-answered-no-data`.

  **A rule that was refused is now judged.** With a `row` function the rule was refused as soon as the tables it judged held more than 16 rows between them: `(rule-kind-not-ported): a hand-written function whose arguments did not settle in 16 rounds`. The engine asked your function about one row for each time it read the rule, and stopped after 16. It now asks about every row at once, so the number of rows no longer matters. Nothing in your rule needs to change.

- 7e2d428: Your own anchor rule is read wherever you give it, and an anchor rule or a field's `split` whose function answers no list of texts no longer passes a rule (bugs 1122, 1136 and 1137).

  **A check that was green can turn red, though you changed nothing.**

  **Judged by your own anchor rule now, not by GitHub's:** `mentions(c, { pattern, resolve: { anchorRule } })` (in Python `mentions(c, pattern=…, resolve={"anchor_rule": …})`). A predicate, a condition or a `select()` over a mention's `link.target.fragment` was handed what GitHub's ids make of the link, whatever your `ids` answered, though your function was right. A link that your renderer breaks was `found`. It is now what `links(c).should().resolve({ anchorRule })` says of the same link. Who is affected: a rule over `mentions()` that gives `resolve` an anchor rule and reads the fragment. Nothing in your rule needs to change; a finding that appears is a link your anchor rule does not make.

  Two things follow there. An `ids` that answers another number of ids than the document has headings now ends the rule in the configuration error `links()` gives (`anchors: the mine rule gave 1 ids for the 2 headings of a.md; …`), where `mentions()` said nothing before. And a finding can disappear: a link to an HTML anchor that your `keepsHtmlAnchor` keeps, or to one of your `aliases`, was handed to your function as broken, and is `found` now.

  **Refused now, where the answer was passed over:**
  - `ids` of an anchor rule (`resolve({ anchorRule })`, `haveLiveTargets({ anchorRule })`, `mentions({ resolve: { anchorRule } })`): an answer that was `false`, `true`, `null`, nothing at all (a function that ends without a `return`), a text, a number or an object left every fragment judged by GitHub's ids instead of yours. A link that GitHub's rule accepts and your renderer does not was green. A list that held something other than texts was written out, so `[1, 2]` made a link to `#2` resolve.
  - `aliases` of an anchor rule: a list that held something other than texts was written out, so `[1]` made a link to `#1` resolve. An answer that was no list was read as no alias, so a link to the alias was a finding that did not say why. `null` and nothing at all are still no alias.
  - `split` of a field (`haveField({ split })`, in Python `have_field(split=…)`): an answer that was no list left the value unsplit. A value that satisfies `oneOf` as a whole passed, though one of its parts does not.

  Who is affected: a rule file in Python or JavaScript whose function answers so; in TypeScript the compiler refuses these answers unless the value is typed `any`. In Python a number was already refused, by `author-function-answered-no-data`, and still is. The rule is now refused, naming the function, what it answered and what to answer:

  ```
  eess-native declined rule "…" (value-not-data): `ids` of the mine anchor rule (`anchorRule`) answered `false` for the 2 headings of a.md. It answers a list of texts, one id for each heading, in order. An answer of another kind is not read as GitHub's ids, since the links would be judged by a rule their author did not write: correct the function.
  ```

  What to write: `ids` answers a list of texts, one id for each heading, in order, with `''` for a heading your renderer gives no id; `aliases` answers a list of texts, the other fragments the id answers to, and `[]` for none; `split` answers a list of texts, the values the one value holds. Nothing an honest answer means to `links()` or `haveField()` has changed: a list of another length than the headings is still the configuration error it was, and `split` answering `[]` is still a field with no value the rule can read.

  The engine before 1.0 threw for most of these answers. It judged three kinds that are refused now. A text was read letter by letter, by `aliases` always and by `ids` where it had as many letters as the document has headings. A `Set` that `aliases` answered was read as a list: spread it, `[...set]`. And a list that held a member that is no text, such as `['a', null]`, threw only where a link missed: where every link hit an id or an alias that is a text the rule was green, before 1.0 and since.

- 03070f1: A corpus beside many files loads in about a third of the processor time (bug 1107). The walk resolved its root again for
  every file it listed, each root of the corpus was tried against every path, and the corpus's key was made of a copy of
  the whole list. Measured on a tree with a million files beside 91 documents, in Node: about 6.9 s of processor time before,
  about 2.5 s after. Every dialect that lists a folder through the kernel's walk (eess-md, eess-py, eess-crossvalidate) gets the
  first part. No answer changes: the same paths in the same order, the same key, the same refusals. The memory a large
  list takes is unchanged, and a folder is still entered unless its name is one of the seven.
- 16013a6: eess-py parses each text once (bug 0896).
  Whether a module binds a name on every way through it was read from a parse of the module's whole text, one for each
  name asked of it. The module's own statements, as that reading reads them, are now kept with the text's facts. No
  answer changes; the first rule of a run that asks about imports takes less time on a large project.
- a1cd446: eess-py works out what each import names once for a run (bug 0897). Every rule about imports or cycles worked it out
  again, though the project, its environment and its runs were the same; the answer is now kept with the run and handed to
  each later rule. No answer changes. A later import rule on a large project takes a quarter of the time it took, and the
  run holds about 2 KB more for each import of the project.
- 5d1dd7d: A run of eess-py's rules made right after a file of the project changed no longer holds the project twice in memory
  (bug 1085). Inside two seconds of a change each rule reads the project again, because a file's time is not trusted until
  it is two seconds old; the read that is not used again is now let go before the next is made, so such a run's peak
  memory is that of any other run (1,743 MB to 895 MB on a project of 3,000 modules). The time such a run takes is
  unchanged, and no answer changes.
- 9d2f971: eess-py: `eess check` now says which folders the project's modules are imported from, and why each is one. A line under the summary names the first eight that every run of pytest shares and the first three that single runs add, each with its reason (the project's folder, a `src` layout its build backend installs, what a bare `pytest` would collect, pytest's `pythonpath`, a folder in `script_dirs`), and counts the rest; in `--format json` it is one of the `notes`. A folder nobody named can be a root, because a file in it has a name pytest collects, and nothing in the report said so before.

  An import that is one file or another "by which root comes first" now names the two roots, each with its reason. Its `Fix:` is now "Give the modules names of their own". It no longer says to "leave the other folders out of the roots", which no option does, nor to judge one folder alone, which judges another project. What does undo a root, and when that is wrong, depends on how your code is run: "Which folders an import is looked up in" in `docs/python.md` says it, and the `Fix:` names that page.

  Two other findings about the roots no longer say to set `project(root=…)` to one of the folders: of an import where too many roots hold modules of one name to try every order of them, and of a file that no order of the roots loads as the module it is. Done, it judged another project, and a run could pass with the violation still there. Each still says what is right: give the modules, or the package, names of their own.

  The words of these findings and of their `Fix:` change, and every report has one more line. In `--format json` the new note stands before the notes of the single rules, so anything that reads `notes` by position finds those one place later. No verdict changes.

- 8d6e45a: eess-py's facts of a file hold no more than their records (plan 1070): the lists that grow as a text is read give back
  what they were given beyond them. The read of a large project holds 4 to 6% less memory; no answer and no time changes.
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

## 1.1.0

### Minor Changes

- a7c9129: eess-binding gains eess-py's whole engine: the native Python dialect (plan 0686), which judges the
  rules eess-py's builders write: `facts`, `resolve` and `rule` under the `eess-py` dialect, and the
  kernel's new `derived` operation, which judges whether what a host derived from the disk itself still
  holds from the stamps the host took, by the kernel's rule for a read (bugs 0797 and 0832). The
  binding's earlier changesets on this branch declared none; this minor carries the binding's release
  for all of it. eess-py pins the binding's version exactly, so it needs a binding that reads these. eess-py's roots and runs
  are held to the disk as the engine's own read is, by the stamps of the paths they were derived from, and derived again
  where one changed (bugs 0831 and 0832); the interpreter's environment is read again for each rule, but once in a run of
  `eess check`.
- 7ef5314: The native library carries eess-py, the Python dialect's engine (plan 0686, tasks 22 and 23): two
  requests over the seam, `facts` (each file's facts, read as the environment's Python reads it) and
  `resolve` (each import resolved as importlib's finders would, over the environment and roots the
  host hands over, running nothing). The library grows by Ruff's parser, vendored: on linux-x64, built as published, from
  18,488,264 to 20,164,680 bytes (+9.1 %; compressed, 7.7 MB to 8.5 MB). eess's own test of
  the binding judges both.

  A third request, `rule` (plan 0686, task 30; spike 0695), takes an eess-py rule as the family's
  recorded rules arrive: the chain its builder writes, with the environment and roots beside it. It judges
  `functions()` with `haveTypeHints` (and its three options) and `notHaveTypeHints`, and `modules()` with
  `notImport` and `onlyImport` over `files()`, `modulesNamed()`, `stdlib()` and `thirdParty()`, both with
  their filters, and `variables()` with its filters alone; a glob or a target that names nothing is a
  finding that says why, what a rule cannot judge (a file that does not parse, an import that resolves to
  nothing, or to another file under another order of the roots) is one that nothing suppresses, `select` hands back what a rule's filters hold of, and every other subject and step is refused by name until it is judged. Each definition's
  facts name its decorators and the line it starts on. The kernel gains the reader of the steps
  every builder shares, and a walk that reports the folders it does not enter; no other dialect's
  answer changes.

### Patch Changes

- c396c01: A run lists two configuration findings that a reader can tell apart as two (bugs 0782 and 0621). `eess-ts check` and
  `checkAll` list a misconfiguration that several rules report once, and took two for one by their file, their rule and their
  subject alone: two failures of one code-block parser for two reasons, or two links on one line that eess-md cannot read, were
  one finding, and it said that it was reported twice. Their line, their message and their `Fix:` are compared too. A run that
  failed on such a finding may list more of them than before; no run that passed fails for it, and one that lists the same
  finding from many rules lists it once, as it did. The same holds of `eess-mermaid check` and of `dedupeConfigFindings`, which a
  script gate calls itself.
- a14c0bc: A baseline for rules written in Python (plan 1063), in the engine. The `eess` run reads the baseline file
  its `filters` name and says on its summary line how many findings it held back, and a run `eess-baseline`
  writes one. Such a file says `"identity": "file-and-count"`: a finding is known by its rule, its file and its
  text, as many times as the file holds it, because eess-py names an element by its text (`# type: ignore`) and
  the rule and the text alone would be one identity for every such comment of a project. What a baseline says
  of itself names the command of the host that wrote the rules.

  For eess-ts one thing is new: `withBaseline()` of a file that `eess baseline` wrote throws, naming the file and
  what to write, where it would have read it as its own and matched nothing or by accident. eess-ts's own
  baseline files, their identity and every sentence it says are what they were.

- 694104c: A pattern the engine cannot read is refused by its text and by the step it was given to, in every
  dialect (bugs 0865 and 0866): `haveNameMatching(): pattern /(?P<x>Foo)/ is not read by the native engine:
Invalid group modifier`, where eess-ts said only the last three words and eess-md that the pattern was
  "neither text nor a pattern". A flag ECMAScript lacks, one written twice, and `u` with `v` are refused as
  JavaScript's own `RegExp` refuses them, where they were passed over; a rule written in TypeScript cannot
  hold one, so no rule's verdict changes. eess-py's `.excluding()` takes `pattern(text, flags)` (plan 0686,
  task 112).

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

- 26762bd: `tableErAgree` and `scenarioCitationsResolve` no longer pass a document or a line over when the function
  you gave them answers a value of another kind than its type says (bug 1040). In 1.0.0 to 1.0.5 such an
  answer was read as "none": the document's entity was not compared, or the line cited nothing, the finding
  was gone and the call was green. The engine before 1.0 reported it or threw.

  TypeScript's types forbid each of these answers, so a typed rule file reaches them only where the answer is
  typed `any` (`JSON.parse`, an untyped import) or, for `null` and `undefined`, where `strictNullChecks` is
  off. A rule file in JavaScript reaches all of them.

  **A check that was green can turn red, though you changed nothing.** The call now throws, naming the
  function, what it answered, the document or line it was asked of, and what it answers:

  ```
  eess-native declined rule "tableErAgree()" (value-not-data): tableErAgree()'s `entity` answered the number 5 for the document docs/job.md. It answers a text, the name of the entity the document describes, or `undefined` to pass the document over. An answer of another kind is not read as none, since the call would pass without what it was asked of: correct the function.
  ```

  `tableErStats` and `scenarioCitationStats` throw the same, and so do the two presets with
  `report: 'return'` and `report: 'warn'`. Nothing waives it.

  Every answer 1.0.0 to 1.0.5 read, and this version refuses:

  | the function answers                                                              | 1.0.0 to 1.0.5 read it as               | write instead                              |
  | --------------------------------------------------------------------------------- | --------------------------------------- | ------------------------------------------ |
  | `entity`: `false`, `0`, a list, an object, or any other value that is no text     | no entity: the document was passed over | the name as a text, or `undefined` to skip |
  | `entity`: a promise (an `async` function)                                         | no entity: the document was passed over | a function that is not `async`             |
  | `extract`: `null`, `undefined`, `''`, another text, a number, `true`              | a line that cites nothing               | `[]` for a line that cites nothing         |
  | `extract`: one citation that is not in a list, a `Set`, a generator               | a line that cites nothing               | an array of the citations                  |
  | `extract`: a promise (an `async` function)                                        | a line that cites nothing               | a function that is not `async`             |
  | `extract`: a list with a hole, or with an item that is no `{ path }`              | the list without that item              | an array of `{ path, title? }` only        |
  | `extract`: a citation whose `path` is no text                                     | the list without that citation          | `path` as a text                           |
  | `extract`: a citation whose `title` is `null`, a number or another value, no text | a citation of the whole file            | leave `title` out, or give it as a text    |
  | the option `extract: 5`, or any other value that is no function                   | the option left out                     | a function, or leave the option out        |

  Where the function answered so for a document or a line that had nothing to find, the call was green and
  right, and it throws now all the same: `(line) => line.includes('.feature') ? cite(line) : null` must
  answer `[]`, and `(doc) => m !== null && m[1]` must answer `undefined` where it answered `false`.

  Unchanged:
  - `entity` answering `undefined`, and `entity` answering `null`, pass the document over. `null` is what
    `m && m[1]` answers; it is read as `undefined` is.
  - `extract` answering `[]`, or a citation whose `title` is `undefined`.
  - `extract: null` or `undefined` as the option left out.
  - A `String` object, and an object with a `toJSON`, are read as what `JSON.stringify` writes of them.

  **What to do:** upgrade and run your checks. Where one throws this way, correct the function as the table
  says. Then read the findings: the document or line that was passed over may have one that was never shown.

  Against the engine before 1.0: it threw a `TypeError` for most of these, and made a finding that named
  `entity`'s answer (`erDiagram does not declare entity '5'`). It read an `extract` that answered `''`, a `Set`
  or a generator, which are refused, and it reported `entity` answering `null` for a document with a diagram
  (`… entity 'null'`), which is passed over.

  The same reading in `scenarioTestsResolve`, `scenariosCovered` and `scenarioExemptionsCurrent` is not fixed
  here: bug 1041.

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

## 1.0.3

### Patch Changes

- 2785b17: `getExportedDeclarations()` answers a file's exports from the read its view came from (bug 0727): on
  1.0.1 an export renamed in place was answered by its new name with its old declaration (`q`, whose
  node read `b = 2`).
- 2785b17: A resolution eess-ts makes while it judges a rule no longer answers from a package's manifest or a
  module check read earlier in the process (bug 0721): the resolver that reads a package's `exports` for
  its types alone is made for each call, and whether a declaration file is a module is kept by the file's
  stamp and asked again once the file changed.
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

## 1.0.2

### Patch Changes

- c2f904d: eess's exported formatters (`formatViolations`, `formatViolationsPlain`, `formatViolationsJson`,
  `formatViolationsGitHub`) cost less than half of what they cost on 1.0.1 (over 100 findings,
  `formatViolationsJson` from about 510 µs to about 120 µs, bug 0710): the engine reads the findings once,
  straight from the request, writes the JSON report as it makes it, and hands the report back beside its
  answer line rather than escaped into it. Every report is the same.
- c2f904d: `resolveLink` on a link whose fragment reaches a Markdown file outside the corpus no longer reads and
  parses that file at every call (up to 5 ms a call on 1.0.1, bug 0712): the engine keeps its reading
  while the file stays as it was (its length, times of modification and of change, inode and device),
  and reads it again when it changes, even when an edit puts its time of modification back. The answer still follows the file, as in 1.0.0 and 1.0.1.
- c2f904d: A call about one node the caller holds (`getElementName`, `createViolation`, `cyclomaticComplexity`,
  `linesOfCode`, `buildFingerprint`) no longer sends the node's whole file with it, and the engine no
  longer parses and walks that file again on every call (bug 0703). The file's text crosses once per
  engine handle and version of its text, and the engine keeps what it reads of it, bounded by weight;
  a file edited or moved in memory is sent again, and a handle that let a file go asks for it again. A call
  costs what its node does, flat in its file's size. Answers do not change. `extractCallbacks` still
  sends its file with every call.

## 1.0.1

### Patch Changes

- 4c0393e: `links(…).select()` asks the engine for its links as tables, each document, block and section path
  written once (bug 0709): over 9,640 links the answer is 2.3 MB where it was 7.1 MB, and a select takes
  about 50 ms where it took about 190 (eess-md 0.19.0: about 130 for a first select). Every selected link
  is as before.
- 4c0393e: eess-md reads a document it holds once (bug 0707). A corpus reads each document's anchors as it loads,
  so the first `#fragment` link into a large document no longer parses the whole document again (a
  first pass of `resolveLink` over 9,640 links: about 325 ms where it took about 425). `collectMentions`
  keeps each loaded document's running text and each compiled pattern: a document asked again costs
  about 70 µs a call where every call took about 1.65 ms (eess-md 0.19.0: about 60 µs). Answers do not
  change.
- 4c0393e: eess-mermaid's reads of a parsed diagram (`parseDirectives`, `validateReferences`, `collectClasses`,
  `collectRelationships`, `collectEntities`, `collectErRelationships`) ask the engine once per diagram,
  at the first read, and answer every later read from what it kept (bug 0708): about 1 to 4 µs a read
  where each parsed the diagram again (47 to 72 µs). A parse costs what it did. Answers do not change, and
  each read hands back its own copy.
- 4c0393e: eess-md's functions called outside a rule (`resolveLink` among them) no longer pay for everything the
  engine holds (bugs 0699 and 0700). After every eess-md request the engine walked every document it
  keeps, in every corpus; it now walks only when a document arrived, with the same memory bound. And a
  held corpus keeps its documents' index and their anchor sets for every call, as eess-md 0.19 did,
  instead of building them again: a link with a `#fragment` cost up to 1.6 ms a call. Measured on 9,640
  links, later passes over every link: `resolveLink` costs 29 to 30 µs a call where 1.0.0 took 91 to 96
  (0.19 took 1.5 to 2.3; what remains is bug 0698's, a design question). With an unrelated 3,000-document
  corpus held as well, the first pass costs 47 µs a call where it cost 331. Answers do not change.
- 4c0393e: `resolveLink(link, corpus)` with the default options, on a corpus `corpus()` loaded, answers from what
  the engine answered for every link of the link's document and kept with the corpus (bug 0698): after the
  first call into a document a call costs about 2 µs (eess-md 1.0.0: about 95 µs; 0.19.0: about 2), flat in
  the corpus's size. The engine answers a batch of documents in one request; a pass over every link asks a
  few batches, however few documents hold links. Answers do not change, and each call hands out its own: an
  answer read from a file outside the corpus is asked again every time, as before; other options, and a
  corpus assembled by hand, are asked as before, and options the engine refuses are still refused. The
  kernel's `@nielspeter/eess/internal` gains the one mechanism dialects keep such answers with
  (`NativeKeptAnswers`, one method, `answer`).

## 1.0.0

### Major Changes

- 91b9d29: The native engine's Node library is published as `@nielspeter/eess-binding`, with one library package
  per platform it claims (`@nielspeter/eess-binding-linux-x64-gnu`, `-linux-arm64-gnu` and
  `-darwin-arm64`), each installed only where it runs. `@nielspeter/eess` depends on it at the same
  version, so an adopter installs nothing more. It starts at 1.0.0 with the rest of the family. The
  library's `version()` names the package's version, and its third-party notices ship in
  `THIRD-PARTY-NOTICES.md`.
