# eess-py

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

- 81113a0: **The first rule of a run is faster where files import with `*`.** For each name that a file took by a `*` import, eess-py asked again which modules that import may take. It asks once for each file now. On a large Django application the first rule of a run takes 2.7 s of processor time instead of 5.5 s. Where few files import with `*`, the time stays about as it was. No verdict changes.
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

## 1.2.0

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

## 1.1.3

### Patch Changes

- adba488: eess-py asks for the `eess` of this release, the one it is tested with. Nothing else changes.
- Updated dependencies [7d8a8f2]
- Updated dependencies [b7fb019]
- Updated dependencies [94f965f]
- Updated dependencies [e92453f]
- Updated dependencies [d1addf3]
- Updated dependencies [56f6174]
  - @nielspeter/eess@1.3.0

## 1.1.2

### Patch Changes

- ad2abfa: eess-py asks for the `eess` of this release, the one it is tested with. Nothing else changes.
- Updated dependencies [4a0f468]
- Updated dependencies [5cf0a98]
- Updated dependencies [4891913]
- Updated dependencies [16c7cea]
- Updated dependencies [6fae4ab]
  - @nielspeter/eess@1.2.0

## 1.1.1

### Patch Changes

- d8a2e62: **`eess-ts baseline` and `eess baseline` no longer empty your baseline when a run could not judge** (bug 1163). With one source file half written, eess-ts judges no rule, and eess-py none of those that select the file, so the findings you had accepted there are not found. The command took that for "all mended" and wrote the file without them: `Baseline updated: 1 → 0 entries`. The next `check --baseline` then failed on every one of them, and the list was gone unless git had it.

  Now the file is left as it is, the command says so and exits 1, as it did:

  ```
  Baseline NOT written: arch-baseline.json is as it was, 12 entries. No rule was judged, so nobody knows what there is to accept. Fix what is listed here, then write the baseline again:
  ```

  The same where only some of the rules could not be judged and the file would lose entries: they may be missing for that alone. That is a rule refused for a file it cannot read, one that examined nothing or could not tell of something it examined, and a rule file that did not load. Where the file would lose none, what the other rules found is written, as before, and so it is where the command only has a waiver without a reason to complain of. A finding that is mended leaves the file at the next run in which everything was judged.

  Who is affected: a script that runs `baseline` over a project with something that cannot be judged, and reads the file after exit 1. A file that would have lost entries is as it was. Where there was no file, there is none if every rule was refused; if only some were, or a rule file did not load, there is one of what the other rules found, which can be 0 entries. It accepts nothing but those.

- Updated dependencies [a32982b]
  - @nielspeter/eess@1.1.1

## 1.1.0

### Minor Changes

- d1a1ad4: eess-py: `and_()`, `or_()` and `not_()` over predicates of your own (`define_predicate()`), imported from `eess_py`. The kernel judges each combination: a "no" decides `and_()` and a "yes" decides `or_()`, whatever another function could not judge (`CannotJudge`); where none decides, what could not be judged fails the rule at that element, under `not_()` too. Each function is asked in the order written, once of an element, and none after the one that decided. A rule that took the three from `eess` was refused before (``satisfy() was given a function with `chain` ``).

  `eess` for Python gains `eess.internal.Combining`, the plan writer of a dialect whose engine reads no combination, which eess-py now needs: the two are installed together. Nothing an npm consumer of `@nielspeter/eess` can observe changes.

### Patch Changes

- ec417c4: `eess baseline` counts entries in the `(+, −)` it prints, as the numbers around its arrow do. Before, it counted each text of a file once, however many entries held it. So a new finding of a text the file already held was written into the baseline as `Baseline updated: 1 → 2 entries (+0, −0)`, with no word that the file now accepts it, and two of a file's three findings mended read `4 → 2 entries (+0, −0)`. They now read `(+1, −0). The +1 are findings this file now accepts that it did not before.` and `(+0, −2)`. Read the `+` before you commit a baseline written again: if you committed one after 1.0.0 printed `+0` beside an arrow that went up, it took in that many findings. `eess check --baseline` was right throughout and failed on the new finding. `eess-ts baseline` does not change.
- 1e72719: `eess baseline` no longer writes a path of your machine into a baseline. Outside a git repository, a baseline kept in a subfolder of the project (`--output tools/baseline.json`) held each finding's file as an absolute path, so the same project in another folder matched none of its entries and reported every accepted finding as new, and `git init` alone changed every entry. The baseline's root is now, where no repository or workspace is above the baseline, the nearest folder that holds the project's `pyproject.toml`, `setup.py` or `setup.cfg`: each file is written from there, the project copied elsewhere still matches, and `git init` in the project's folder moves no entry.

  Where the root does not hold a file the rules found, whatever the root was found by, the baseline is refused by the name `baseline-root-holds-not-every-file`, with the root it took and what to do, and nothing is written; before, it was written with your machine's paths and `eess baseline` exited 0. That is so inside a repository too: a `project()` that names a folder outside the repository, or a baseline under a nested `.git`, is refused where it was written. A file spelled through another folder (`tools/../app/m.py`), with `./`, a doubled `/` or a trailing one is read as the file it names before it is tested, written and known: it is one text with its plain spelling. A file spelled plainly, which is every file eess-py reports, is known by the hash 1.0.0 gave it.

  A baseline inside a repository is written exactly as before where the repository holds every file found, and `eess check --baseline` reads every baseline 1.0.0 wrote as it did: the root a file records is read first. Outside a repository, the next `eess baseline` of a baseline that lies in a subfolder, or under a `package.json` further up than the project's own file, writes new entries once (`No entry survived`). `eess-ts baseline` and `withBaseline()` do not change.

- e4d7370: `--format github` names a file from the repository's folder, in every dialect's command line. In a GitHub Actions run a project in a subfolder of its repository, checked from its own folder, got annotations with `file=` written from that folder, which GitHub showed on no file. The path is now written from `GITHUB_WORKSPACE` where it is set and holds the file, so the annotation is shown on the pull request's file. Where the variable is not set, or does not hold the file, the path is from the folder the command runs in, as before; `formatViolationsGitHub()` called by your own code is unchanged. Two limits: a checkout that is not at the workspace (`actions/checkout` with a `path`) gets paths that begin with that `path`, and a Windows runner, whose workspace is a path of a drive, keeps the path from the working folder. GitHub's pages do not say what `file=` is read from, so this is inferred, and a step of this repository's own CI holds it.
- f8b3e80: One `eess check` reads a project once, however many rule files name it (bug 1083). Each rule file's `project()` made a
  handle of its own, so two rule files cost twice one, and a helper module that held the one `p` did not help. Within a run
  every project is now judged on the run's one handle, which keeps a read by the folder, `script_dirs`, `ignore`, the roots
  and the runs it was made with: rule files that name the same project share its read, and projects that are read otherwise
  do not. Nothing is kept after the run. Within two seconds of a change to the project each rule still reads it again, as
  before. `clear()` of one project in a run forgets the read of every project of that run.
- 846b76b: eess-py's README says what an adopter of 1.0.0 needed and did not find: which command installs it in a project that uv keeps from a lock (`uv add --dev eess-py`, or `uv add --group test eess-py` where CI installs that group; the next `uv sync` removes what `uv pip install` put there), that `.rule()` takes `docs=` and where it is shown, that a glob takes alternatives in braces (`do_not_reside_in("app/{db,migrations}.py")`), what the line "the rule that looked at least" is for, and what a waiver with no reason and a waiver left over a clean line do. The package's code is unchanged. It is a `patch` and not `none` because the README is the page PyPI shows, and it is the page that misled the first adopter: with `none` it would stay up until something else shipped.

  The Python packages say what "Beta" promises, where they said "in the making: what a rule says may still change": a fix can turn a run that was wrongly green red in any release, and each such change is named in the changelog; anything else that changes what a rule says is a major version. That is on the pages PyPI shows for `eess-py`, `eess-md`, `eess-gherkin`, `eess-mermaid` and `eess-crossvalidate`, and each one's summary line says "Beta". Nothing an npm consumer of the four `@nielspeter` packages can observe changes: the bump is for their Python pages.

- 9d2f971: eess-py: `eess check` now says which folders the project's modules are imported from, and why each is one. A line under the summary names the first eight that every run of pytest shares and the first three that single runs add, each with its reason (the project's folder, a `src` layout its build backend installs, what a bare `pytest` would collect, pytest's `pythonpath`, a folder in `script_dirs`), and counts the rest; in `--format json` it is one of the `notes`. A folder nobody named can be a root, because a file in it has a name pytest collects, and nothing in the report said so before.

  An import that is one file or another "by which root comes first" now names the two roots, each with its reason. Its `Fix:` is now "Give the modules names of their own". It no longer says to "leave the other folders out of the roots", which no option does, nor to judge one folder alone, which judges another project. What does undo a root, and when that is wrong, depends on how your code is run: "Which folders an import is looked up in" in `docs/python.md` says it, and the `Fix:` names that page.

  Two other findings about the roots no longer say to set `project(root=…)` to one of the folders: of an import where too many roots hold modules of one name to try every order of them, and of a file that no order of the roots loads as the module it is. Done, it judged another project, and a run could pass with the violation still there. Each still says what is right: give the modules, or the package, names of their own.

  The words of these findings and of their `Fix:` change, and every report has one more line. In `--format json` the new note stands before the notes of the single rules, so anything that reads `notes` by position finds those one place later. No verdict changes.

- bf306a6: The summary of `check` counts as failing only a rule that has a finding left, in every dialect's command line. With `--baseline` (and with `--changed`), a rule whose every finding was held back was still counted: three rules, two of them with an accepted finding each and one new finding of the third, read `3 of 3 rules failing · 1 violation`. It now reads `1 of 3 rules failing · 1 violation`. The findings shown and the exit code were right and do not change; a run with no baseline and no `--changed` says what it said.
- Updated dependencies [3bb8523]
- Updated dependencies [6ed8b5d]
- Updated dependencies [06cc653]
- Updated dependencies [d1a1ad4]
  - @nielspeter/eess@1.1.0
