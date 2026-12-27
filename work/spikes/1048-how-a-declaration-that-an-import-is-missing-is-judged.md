# [Spike 1048](./1048-how-a-declaration-that-an-import-is-missing-is-judged.md): how a declaration that an import is missing is judged

Run 2026-12-27, time-boxed to two hours (it used about that), on `eess-py-spike-92`, cut from `eess-py` at 7ea452c6, for
task 92 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md): `expectMissing(…)` naming an
import that resolves to nothing. Records only; no engine code. Three questions: what one declaration means for a name
that one environment lacks and another holds; which cells of the conditions' answers a declared import may turn into a
pass, and what closes each; and the order of the build.

**Answer, as revised after the enforcement review of this record (2026-12-27; "Revised" below).** (1) No new form of the
declaration: where a name is missing in one environment and present in another, the rule file says so in Python, and the
strict declaration expires in each. Measured, the need is rare and is one name: of the 26 projects of the wide comparison,
6 have both environments installed, and the only name one of them lacks and the other holds is `annotationlib`, the
standard library's since 3.14, in three of the six. (2) Only a name whose first part nothing holds can be declared. A
declared import is settled by its name in three cells that pass, each resting on a name and not on elimination; under
`notImport(files(g))` and `onlyImport(thirdParty())` the cause stays, and its advice says what does settle it. (3) Four
pull requests of about a day: staleness as a finding nothing lowers; the declared import, with what contradicts and
expires it; the advice; the measurement.

## What the family already does

1. **A declaration about what a rule selects expires.** `.expectEmpty()` holds while the rule examines nothing and is the
   kernel's finding the day it examines something; `.expectAllExcluded()` holds while every finding is waived. Each is
   judged in the run it is written for, and neither has a form that says "sometimes".
2. **A stale exclusion is a notice, not a failure.** `.excluding()` that waives nothing is said ("Unused exclusion … it
   may be stale"), and `silent()` hushes it; whether it should fail is out of scope by
   [bug 0789](../bugs/fixed/0789-eess-py-fails-a-rule-for-an-unused-exclusion.md). So the family has both a strict
   declaration and a lenient one, and the lenient one is lenient because a waiver that waives nothing hides nothing.
3. **`.expectMissing()` is strict.** It is refused where no condition of the rule names the name
   (`plan.rs`, `missing_is_named`), and expired where the name has a module
   ([bug 0857](../bugs/fixed/0857-expect-missing-is-accepted-for-a-module-that-exists.md)).
4. **Across the runs of pytest in one request the name is the rule's** (`imports::of_the_runs`,
   [bug 0915](../bugs/fixed/0915-a-name-that-one-run-alone-has-reds-its-rule-both-ways.md)): a declaration has expired
   where any run has the name, and an undeclared name is right where any run has it. That is one declaration for several
   sets of roots. It is not one for several environments: a request carries one interpreter's path
   ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 1), so two environments are two
   requests, and nothing in one knows of the other.
5. **Rules are code** ([ADR-006](../../adr/006-framework-rules-architecture.md)). A rule file is Python, and
   `docs/python.md` already says of the declaration that "it is about the environment, so a rule may need it on one
   machine and not on another".

## Method

A script outside the repository (`~/.cache/eess-py-conditions/measure92.py`, deleted with the branch's cache) read every
`.py` file of each of the 26 projects of the wide comparison (`~/.cache/eess-py-wide`, each with a venv for CPython 3.12
and one for 3.15), took the first name of every absolute import, and asked each venv's own interpreter, run with `-I`,
whether `importlib.util.find_spec` finds it. Nothing of a project is imported. 18 s. The engine was not run: the
question is what the environments hold, and the engine's reading of an import that nothing holds was measured for the row
before (task 37's entry: 251 and 215 causes over seven packages).

The cells of question 2 are read from the code at 7ea452c6: `Condition::forbids` and `Condition::allows`
(`native/crates/eess-py-native/src/imports.rs`), `Modules::is_settled` and `Modules::nowhere`
(`native/crates/eess-py-native/src/modules.rs`).

## Measured: is one name in one environment a real need

|                                                     | projects | names imported | no finder in either | only 3.12 lacks | only 3.15 lacks |
| --------------------------------------------------- | -------- | -------------- | ------------------- | --------------- | --------------- |
| both environments installed                         | 6        | 404            | 77                  | 3               | 0               |
| the 3.15 environment bare (nothing installed in it) | 20       | 821            | 158                 | 2               | 183             |

- **Installed in both** (attrs, Django, pydantic, and three members of langchain): the three names that one environment
  lacks are one name, `annotationlib`, in attrs, Django and pydantic. It is the standard library's since 3.14, and each
  imports it behind a check of the version (`if PY314:` in Django). No third-party package is in one environment and not
  the other.
- **The 77 that neither has** are the row's main case: in Django `MySQLdb`, `psycopg2`, `IPython`, `bpython`,
  `colorama`, `msvcrt` and `winreg` (another platform's), and the names of its own test folders, which no root gives; in
  pydantic `numpy`, `pandas`, `sqlalchemy`, `mypy`, `hypothesis` and other optional packages.
- **A bare environment** lacks everything, the project itself among it. That is an environment that is not installed,
  which a note beside every verdict already says ("run the rules where their packages are installed"). Declaring 183
  names missing there would be wrong, and no form of the declaration should make it easy.

So the need is real for names that no environment has (77 of 404), and rare for a name that one has and one lacks: one
name, and that one a module of the standard library that came with a version. The row's own count from an adopter's
workspace agrees in kind: of 32 names its rules forbid, 21 are in no environment and one is in one of its two.

## Question 1: one declaration for a name that one environment lacks and another holds

| the choice                                                                                               | what the author writes         | can it go stale loudly                                                                             | what it costs                                                                                                                                                                                                         |
| -------------------------------------------------------------------------------------------------------- | ------------------------------ | -------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **A. A declaration that says where**: `expect_missing("annotationlib", where="python_version < '3.14'")` | one line, in a marker language | yes: missing where it says, present elsewhere, or a finding                                        | a marker language to read and to record on four Pythons (PEP 508's, or a part of it), a second meaning of "expired", and a new argument in every host's builder, for one measured name                                |
| **B. A declaration that never expires**: `expect_missing("x", may_be_there=True)`                        | one line                       | only where nothing names it; a package that should be installed and is not is then silent for ever | the strict form's whole point: a package uninstalled by accident reads as declared                                                                                                                                    |
| **C. The rule file says it in Python**: the names declared are computed by the author's own `if`         | two lines (below)              | yes, in each environment: the strict declaration is judged where it is given                       | nothing in the engine; a paragraph in `docs/python.md`                                                                                                                                                                |
| **D. The engine knows which names are the standard library's in another Python it claims**               | nothing                        | not a declaration                                                                                  | a table of the standard library's names for 3.12 to 3.15 in the engine, and a new answer ("the standard library's of another Python"): closes the one measured name with no word from the author, and is its own task |

```python
import sys
from eess_py import modules, modules_named, project

rule = modules(project(".")).that().reside_in("app/**").should().not_import(modules_named("app.infra"))
if sys.version_info < (3, 14):
    rule = rule.expect_missing("annotationlib")
```

**Recommended: C, and D recorded as a task of its own, not built with task 92.** C is what the family does everywhere
else (a rule is code, and a declaration is strict in the run it is written for), it keeps expiry in both environments,
and the measurement gives no reason to pay for A. B is the one to refuse: it cannot go stale where it matters. The row's
acceptance, "one declaration holds in both environments", is met by one statement in the rule file, which is where an
author already writes what differs between machines. One thing to watch with C: a condition computed from the fact
itself (`if importlib.util.find_spec("x") is None`) is choice B written by hand. The page should show the version check
and say so.

## Question 2: which cells a declared import may turn into a pass

### Revised

The first version of this section treated "an import that nothing holds" as one kind, passed `notImport(files(g))` on a
declaration, and had no row for `from m import x`. The enforcement review of the record
(twenty projects measured on the engine at this branch's base, each under `notImport(modulesNamed("subprocess"))`,
`notImport(files("**/secret/**"))` and `onlyImport(thirdParty())`; its cases are cited below as H1 to H19) found three
things to change before any code, and the coordinator decided each on 2026-12-27, with the review's measurement as its
ground. They are D1 to D3 below, and the table is the one to build from.

**D1 (the coordinator's, 2026-12-27): two kinds of name, not one.** `Modules::nowhere` marks as missing any absolute name
that no finder declines, and that includes a name whose first part is found. Measured (H17, H18, H9): `import
requests.packages.urllib3` with `requests` installed, `import six.moves.urllib` with `six` installed, `import app.db`
where `app/__init__.py` moves its `__path__`, and `import app.schema_pb2` that a build makes are each said today to be
"neither a module of the project nor installed", and Python loads a module for each. A declaration would have turned each
into a pass.

- **Declarable: a name whose first part nothing holds** (`MySQLdb`, `psycopg2`). The cells below are of these alone.
- **Not declarable: the first part is found and a later part is not.** A package that is there and serves a name eess-py
  does not read is not missing. The declaration is a finding of the rule itself, in words that say why ("`six` is
  installed: what it gives as `six.moves.urllib` is not read, and cannot be declared missing"), and the cause of the
  import stays: [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 7, as corrected on
  2026-12-26, says that an import by a registered name is of a module no file holds, and is not known.

**D2 (the coordinator's, 2026-12-27): a `from m import x` of a declared `m` is judged by `m` and by `m.x`.** So is
`__import__("m", fromlist=["x"])`, which the engine reads as that statement. Measured (H19): `from ghost import db` is
answered today by the name `ghost`, and under `notImport(modulesNamed("ghost.db"))` it is a cause. With `ghost` declared,
where a target names `m.x`, or a prefix of it beyond `m`, the import is a finding or stays a cause, never a pass.

**D3 (the coordinator's, 2026-12-27): `notImport(files(g))` stays a cause, as `onlyImport(thirdParty())` does.** Its pass
would say "no file of the project is it", which is the same elimination, resting on the contradiction check alone, and
every gap of that check is a false pass there. The review counts five gaps: a module of the project outside the folder
read; a package an installer renames (H15: `my-secret/` imported as `my_secret`); a module a build step makes outside any
package (H8: `schema_pb2` from a `.proto`); a vendored copy registered under another name (H11); and a name under the
project's own package that is found (D1's). So of the four cells that went from a cause to a pass in the first version (its summary said five, a miscount of its own table), three remain, each resting on a name (the rule's own target, the standard library's list), which the gaps do not touch.

### The table

An import whose first part nothing holds (`Thing::Unplaced` with `missing`, and D1's first kind). "Cause" is the
unsuppressable finding that the rule cannot judge.

| the condition and its target                                                                                    | today                                                     | with the name declared | direction        | what it rests on                                                                                             |
| --------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------- | ---------------------- | ---------------- | ------------------------------------------------------------------------------------------------------------ |
| `notImport(modulesNamed(T))`, the name one of `T`                                                               | finding                                                   | finding                | none             |                                                                                                              |
| `notImport(modulesNamed(T))`, no name of the import one of `T` (a prefix of one is none of them)                | pass where the six conditions of task 37 hold, else cause | pass                   | cause to pass    | the names of `T`, and the contradiction check                                                                |
| `notImport(modulesNamed(T))`, `from m import x` with `m` declared and `m.x` one of `T` (D2)                     | cause                                                     | finding                | cause to finding | safe: the statement asks for `m.x`                                                                           |
| `notImport(files(g))` (D3)                                                                                      | cause                                                     | **cause**              | none             | the advice says what settles it: give the root that holds the file, or forbid the module by its name         |
| `notImport(stdlib())`                                                                                           | cause                                                     | pass                   | cause to pass    | the standard library is known by name: a name of it would resolve, or be declined by name                    |
| `notImport(thirdParty())`                                                                                       | cause                                                     | finding                | cause to finding | safe: see "Cause to finding" below                                                                           |
| `onlyImport(modulesNamed(T))`, the name one of `T`                                                              | cause (allowed only under `except ImportError`)           | pass                   | cause to pass    | the rule allows the name itself, whatever bears it                                                           |
| `onlyImport(modulesNamed(T))`, the name none of `T`; and `from m import x` where `T` has `m` and not `m.x` (D2) | cause                                                     | finding                | cause to finding | safe                                                                                                         |
| `onlyImport(files(g))`                                                                                          | cause                                                     | finding                | cause to finding | safe: the finding is red whatever the gaps hide                                                              |
| `onlyImport(stdlib())`                                                                                          | cause                                                     | finding                | cause to finding | safe                                                                                                         |
| `onlyImport(thirdParty())`                                                                                      | cause                                                     | **cause**              | none             | the advice is to allow the name: `only_import(third_party(), modules_named("MySQLdb"))` with the declaration |

**The second row as corrected (decided by the coordinator, 2026-12-27, on the measurement of the review of the second step).**
The row read "the name none of `T` and no prefix of one", and the build passes `import MySQLdb` under
`notImport(modulesNamed("MySQLdb.cursors"))`. The build is right and the row's words changed: an import of a package is
not an import of a module under it, which is how every import that resolves is judged (`import six` under
`not_import(modules_named("six.moves"))` passes), and `from m import x` is `m.x` and nothing deeper. A declared name is
judged as a name that resolves would be, and no stricter. The review's four rows are its cases, recorded in
`cases/py-rules/declared` with the same two shapes over a package that is installed beside them, so that the two cannot
drift apart: `import MySQLdb` under a target `MySQLdb.cursors` or `MySQLdb.cursors.x` passes; `from MySQLdb import cursors`
under `MySQLdb.cursors.x` passes; under `MySQLdb.cursors` it is the finding.

**A declared target (decided by the coordinator, 2026-12-27, on the rows of the two reviews of the second step).** A
declared name that is a target of the rule was asked only whether a file is found as it (expired). It is asked three
things more, in this order, and each is a finding of the rule itself that nothing lowers:

1. **Whether the name is there as an import's door reads it** (`Modules::there_at_all`): a folder with no Python in it
   too, which Python imports. "has expired: `gone` is `gone`". One question for both doors: a folder of data or templates
   at a root (`config/`, `static/`) that shares its name with a module elsewhere in the tree would otherwise hold the name
   for the one question and not be there for the other.
2. **Whether it lies under a package whose `__path__` moves, or may** (`extend_path`, or an `__init__` that is not read).
   That takes D1's answer for an import of such a name: it cannot be declared ("declares what cannot be missing: `app` is
   there, and what it gives as `app.db` is not read"), and the target stays not known, as without the declaration.
3. **Whether the project bears it.** A file that would be the whole name under a folder nobody gave, which is no package
   itself, bears it, whatever holds the name's first part (`other/app/legacy.py` for `app.legacy`: `Modules::bears_whole`,
   what an import's cause asks). So does what bears the name's first part where nothing with Python in it holds that
   (`lib/gone.py` for `gone`, in the words of the rule without the declaration). What another run of pytest has is that
   run's, and is declared for this one.

What stays declarable, on purpose: a target under a package that is found and that no file bears (`app.legacy`, kept as
a guard after the module went, the declaration's first use), and a name another run of the same request holds (the
package's own page, `only_b`). `Modules::declarable`, asked whole, would refuse both, for it answers "borne" for any name
whose first part the project has. A pass by a declared target over a file the project bears is older than the second
step; this closes it.

**If a third green is found at this door**, a declared target is asked `declarable` whole, with those two uses excepted by
name in the code and everything else refused. Beside what is refused today that would refuse: a target under a package
that is found where a file of the project lies in the package's own folder tree under another name of its first part (a
vendored copy, `vendor/app/…`, inside a package), a target whose first part is a module and not a package (`six.moves`,
which is a "names no module" of the target today and may be declared), and a target whose first part only a file under a
package bears.

**The contradiction check, and which function it is.** A declaration is contradicted where something in the project's
folder could be imported by the name's first part. That is `Modules::stems` (`native/crates/eess-py-native/src/modules.rs`):
every name something under the project's root could be imported by, over files that are ignored, left out, behind a link,
stubs and extensions too, with whether every folder was read. `Modules::bears` asks it today only where nothing holds
the first part (`unheld`), and `Condition::bearer` says which file bears the name. For a declaration it is asked of the
stems whether or not something holds the first part, so that a name under the project's own package (`app.db`,
`app.schema_pb2`) is said in the check's own words and not as D1's refusal of an installed package. A contradicted
declaration is a finding of the rule itself ("`.expect_missing("db")` declares a name that `app/db.py` bears: give its
folder as a root"), and where a folder was not read the cause stays. Measured by the review as borne today, each by its
sentence: a file at any depth (H1), a package's folder (H2), a `src` layout (H3), a folder with no `__init__` (H4), a
folder that holds only folders (H5), a stub alone (H6), an extension module (H7), a folder a `sys.path.insert` would give
(H10), an implicit relative import (H12), a file in a folder the walk leaves out (H13). Its gaps are D3's five; with D3
none of the three cells that pass rests on it alone.

**Stale, expired and contradicted, each a finding of the rule itself that nothing lowers.** A declared name is stale
where no target of the rule names it, no step asks for it, and no import of a module the rule selects whose first part
nothing holds has it as its name or as a dotted prefix of it; with several runs, where no run has such an import. It has
expired where the name has a module, in any run, as today. Staleness cannot stay a refusal at the reading of the plan,
for it needs the facts: it moves into the judging. A refusal fails every door; so must these three: unsuppressable, red
under `.warn()` and at `violations()`, as a cause is.

**No declaration needs to say where the import is written.** The rule's own filters say which modules it is about, and
staleness is asked of those. The review tried to keep a declaration alive on another import and could not construct it:
staleness is asked by name, and one name is one answer in a run, so an import in a test file that keeps the declaration
alive is the same missing name as the one in the code. What can differ under one name is which file bears it, which is
the contradiction check's.

**Cause to finding is not a weakening** (the review's conclusion, taken as it stands). A finding can be waived and
`.warn()` lowers it, where a cause cannot be lowered. But declaring and then waiving are two acts, each written in the
rule file and each said in the output; the finding is "this import breaks the rule", and under every gap the truth breaks
it less, not more. The label can be wrong where a gap applies (H11's `six` is the project's vendored file, not a third
party), and it is still red. No decision is needed.

**Left out of the declaration, each staying as it is today:** a relative import; a name that a finder or a `.pth` line may
serve (it is declined, not missing); a name whose first part is found (D1); an import by a computed name (task 96's,
which names the place and not the module).

**Seen on the way, not this task's:** under task 37's narrow version an undeclared import already passes
`notImport(modulesNamed("subprocess"))` in silence for a generated module that is not there (H8), a vendored copy under
another name (H11) and `from ghost import db` (H19). Right for that target; it shows that the pass by name exists before
any declaration.

## Question 3: the order of the build

Each about a day, each a pull request that closes on its own. `imports.rs`, `modules.rs` and the import part of `rules.py`
are free again. The review found the order safe. Its seven points for the build's acceptance are the lines marked
"Acceptance" under the step each belongs to.

1. **Staleness is a finding, made where the rule is judged.** `plan.rs` (`missing_is_named` goes), `judge.rs`
   (`PyRule::faults`), `rules.py` (`read_rule`, `target_faults`). No verdict moves but for the two recorded rules that
   are refused today ("declares a name no condition of the rule has"; one in `imports`, one in `calls`), which become
   findings: both sets recorded again. Rows for the three sources of a name (a target, a step, nothing).
   - Acceptance: a stale and an expired declaration are unsuppressable, red under `.warn()` and at `violations()`, as
     `test_what_cannot_be_judged_is_lowered_by_nothing` asks of a cause. Step 1 turns a refusal, which nothing lowers,
     into a finding; it must lose nothing by that.
2. **The declared import**, as one fail-closed unit: the cells of the table that move, D1's refusal, D2's row, the
   contradiction, staleness asked of the imports of the modules selected, expiry for an import's name. `imports.rs`
   (`Condition::forbids`, `Condition::allows`, `faults`), `modules.rs` (`nowhere` tells the two kinds apart; `bears`
   asked of the stems for a declaration), `defined.rs` (the words of an expired one), `rules.py`
   (`Project.import_condition`, `target_faults`). Recorded: a rule for each cell, twice (declared, not declared), in
   `imports`; the cases of `identity` named "a name nothing has" answered again with a declaration beside them;
   `workspace` only if its words move.
   - Acceptance: Python says that the import is missing. For every import a recorded rule passes as declared, the
     recorder's own run of the fixture raises `ModuleNotFoundError` for that statement, under each order of the roots,
     and the recording stops where Python binds a module. No file of `rewritten_at_run_time` may excuse it. This is the
     independent oracle for the word "missing", and it would have shown D1's four imports.
   - Acceptance: a recorded rule for each shape the contradiction check closes, as a contradiction: H1 to H7, H10, H12
     and H13 above; and one where a folder was not read, where the cause stays.
   - Acceptance: a contradicted declaration is lowered by nothing, as step 1's two are.
   - Acceptance: the pass says what it rests on. A rule that passes an import as declared names it in what a run prints,
     with a count, as an unused exclusion is named; a finding that exists only by the declaration
     (`notImport(thirdParty())`) says so in its words. The receipt of
     [ADR-014](../../adr/014-the-emitter-refuses-a-verdict-without-evidence.md) carries a rule's declarations: this is
     read from it.
   - Acceptance: prefixes, both ways. `expect_missing("google")` and an import of `google.cloud.storage`; a declared
     `google.cloud` when `google` gains a module and `google.cloud` does not, which must end as one of expired, stale
     or D1's finding, loud; a namespace portion that arrives with another package.
   - Acceptance: several runs. Expired where any run has the name, stale where no run has the import; a member whose
     root holds what another member lacks ends as the contradiction, not as a declaration that holds.
   - Acceptance: a sabotage row for each cell and for the contradiction, one for D1's refusal and one for D2's row.
3. **The advice.** `modules.rs` (`nowhere`, `INSTALL_OR_CORRECT`), `imports.rs` (`advised`), `rules.py`'s words. What it
   says in the three cells that a declaration settles is the owner's (below); in `notImport(files(g))` it says to give the
   root or forbid the module by name, and in `onlyImport(thirdParty())` to allow the name. This moves the words of many
   recorded findings (`imports`, `identity`, `workspace`, `remedies`, whose remedies are tried: the evaluator's `tried`
   learns to make the declaration). The description's doc of `expectMissing` and `docs/python.md`.
4. **The measurement.** The causes of the seven packages counted again with `wide_rules.py`, each import whose first part
   nothing holds declared, and the plan's entry. No code but the recorder's.
   - Acceptance: the declared names are counted by D1's two kinds and by cell (pass, finding, cause), and the count
     shows that no finding is lost.

**Left out of task 92:** choice D of question 1; any form of A or B; a builder that takes `expect_missing()` with no
name.

## The Python `if` around a declaration

The review's conclusion, taken as it stands: a declaration made under a condition leaves no trace in the plan, so no
builder and no engine can tell `sys.version_info < (3, 14)` from `find_spec("x") is None`. The family has no mechanism
here. By [ADR-009](../../adr/009-agent-first-failure-surfaces.md) a rule that cannot fail is the thing to refuse, and
this cannot be refused, so its row in an enforcement table is tier 5, `manual`, and the page says that a condition
computed from the fact is a declaration that never expires. Two things shrink it: the pass says the declared names on
every run (step 2's acceptance), so a reviewer sees them; and choice D would remove the one measured reason to write the
`if` at all, after which the page can say that a declaration under a condition is right only for a version or a platform.

## For the owner

None of these is a fail-closed question; each is how much an author may declare away, or what a criterion means.

**Decided so (the coordinator, 2026-12-27, following the recommendations below; the owner may overrule).** (1) "One
declaration" is read as one statement in the rule file, written into the row, and the standard library's names of other
Pythons become a task of their own, a spike first. (2) The remedy keeps "install the package that provides it" first,
offers the declaration only with its condition, and not at all where the run's note already says that the environment
holds none of the project's packages. (3) A declaration under a condition is allowed, and shown in `docs/python.md` with
the warning.

**The row's acceptance, "one declaration holds in both environments".** Choice C meets it only if it is read as "one
statement in the rule file", which is a change of the criterion: the declaration itself is still judged in one
environment. Recommended: accept that reading and write it into the row, for the measurement finds one name in six
projects that would use anything more, and choice D as a task of its own closes that name without a word from the
author.

**The advice "or declare it missing".** Step 3 would put it in the remedy of every import whose first part nothing holds.
The review counts 516,331 such causes over the 314 public projects, most of them from an environment that is not
installed, which is the case where a declaration is wrong, and the advice makes it one paste away. Recommended: the
remedy keeps "install the package that provides it" first and offers the declaration only with its condition, "where no
environment that runs these rules has it, declare it missing"; and it is not offered at all where the run's note already
says that the environment holds none of the project's packages.

**A declaration under a condition.** Whether an author may write the `if` at all is not the engine's to stop (above).
Recommended: allow it, show the version check in `docs/python.md` with the sentence on a condition computed from the
fact, and rely on the pass naming what it rests on.

## Risk

- The contradiction check rests on the walk having read every folder, and has the five gaps D3 names. After D3 no cell
  passes on it alone; step 2 is still where a false pass could enter, and its acceptance lines are the review's.
- Step 3 moves the words of several large sets at once. It is words only, and is kept apart from step 2 so that a
  difference in step 2's recording is a verdict and nothing else.
- The measurement asked first names with `find_spec`, not the engine: a name that a finder serves and no folder holds
  counts as found here and is declined by the engine.
  The one name of the row "installed in both" is the standard library's, which no finder decides.

## Not measured

- The adopter's workspace of the row (32 names, 21 and 1): not on this machine's wide cache; its counts are the row's.
- How many of the 77 names are imported from modules a typical rule selects, rather than from tests and tools: step 4's.
- Whether D's table is small: the standard library's names differ between 3.12 and 3.15 by a few tens, not counted here.
