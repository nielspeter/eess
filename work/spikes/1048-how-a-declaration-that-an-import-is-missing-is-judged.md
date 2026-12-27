# [Spike 1048](./1048-how-a-declaration-that-an-import-is-missing-is-judged.md): how a declaration that an import is missing is judged

Run 2026-12-27, time-boxed to two hours (it used about that), on `eess-py-spike-92`, cut from `eess-py` at 7ea452c6, for
task 92 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md): `expectMissing(…)` naming an
import that resolves to nothing. Records only; no engine code. Three questions: what one declaration means for a name
that one environment lacks and another holds; which cells of the conditions' answers a declared import may turn into a
pass, and what closes each; and the order of the build.

**Answer.** (1) No new form of the declaration: where a name is missing in one environment and present in another, the
rule file says so in Python, and the strict declaration expires in each. Measured, the need is rare and is one name: of
the 26 projects of the wide comparison, 6 have both environments installed, and the only name one of them lacks and the
other holds is `annotationlib`, the standard library's since 3.14, in three of the six. (2) A declared import is settled
by its name in every cell but one: under `onlyImport(thirdParty())` the cause stays, and its advice is to allow the name.
What closes the others is one check the engine already makes: nothing in the project's folder could be imported by the
name. (3) Four pull requests of about a day: staleness as a finding; the declared import, with what contradicts and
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

An import that nothing holds (`Thing::Unplaced`, `missing`: absolute, and no finder or `.pth` line that may serve it) is
answered today as below. "Cause" is the unsuppressable finding that the rule cannot judge.

| the condition and its target                        | today                                                     | with the name declared | direction        | what closes it                                                                                                                                                           |
| --------------------------------------------------- | --------------------------------------------------------- | ---------------------- | ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `notImport(modulesNamed(T))`, the name one of `T`   | finding                                                   | finding                | none             |                                                                                                                                                                          |
| `notImport(modulesNamed(T))`, the name none of `T`  | pass where the six conditions of task 37 hold, else cause | pass                   | cause to pass    | C1                                                                                                                                                                       |
| `notImport(files(g))`                               | cause                                                     | pass                   | cause to pass    | C1                                                                                                                                                                       |
| `notImport(stdlib())`                               | cause                                                     | pass                   | cause to pass    | the standard library is known by name: a name of it would resolve, or be declined by name                                                                                |
| `notImport(thirdParty())`                           | cause                                                     | **finding**            | cause to finding | safe: it is not the project's (C1) and not the standard library's, so it is somebody else's. A finding can be waived where a cause cannot, which is what a waiver is for |
| `onlyImport(modulesNamed(T))`, the name one of `T`  | cause (allowed only under `except ImportError`)           | pass                   | cause to pass    | the rule allows the name itself, whatever bears it                                                                                                                       |
| `onlyImport(modulesNamed(T))`, the name none of `T` | cause                                                     | finding                | cause to finding | safe                                                                                                                                                                     |
| `onlyImport(files(g))`                              | cause                                                     | finding                | cause to finding | safe: by C1 no file of the project is it                                                                                                                                 |
| `onlyImport(stdlib())`                              | cause                                                     | finding                | cause to finding | safe                                                                                                                                                                     |
| `onlyImport(thirdParty())`                          | cause                                                     | **cause**              | none             | C2                                                                                                                                                                       |

**C1, the declaration is contradicted where the project could bear the name.** The engine already asks, for the narrow
version of task 37, whether anything in the project's folder could be imported by the name's first part (`Modules::stems`,
over files that are ignored, left out, behind a link, stubs and extensions too, and only where every folder was read), and
already says which file bears it (`Condition::bearer`). A declaration of a name that the project bears is a finding of the
rule itself, "`.expect_missing("db")` declares a name that `app/db.py` bears: give its folder as a root", unsuppressable,
and where a folder was not read the cause stays. This is what keeps "a project module missing only because a root was not
given" from being declared away in the four cells that pass. What it does not close, to be stated in the page: a module of
the project that lies outside the folder the rules read (another member of a workspace that is not walked), and a package
that an installer renames.

**C2, the one cell that stays a cause.** Under `onlyImport(thirdParty())` the pass would rest on "it is nobody's, so it is
somebody else's", which is elimination in the direction that passes, and C1's two gaps are exactly the cases where it is
wrong. The cause stays, and its advice names the exact way out: allow the name, `only_import(third_party(),
modules_named("MySQLdb"))` with `.expect_missing("MySQLdb")`, which is the sixth row and rests on nothing but the name the
author wrote. No declaration needs to say where the import is written: the rule's own filters say which modules it is
about, and staleness is asked of those.

**Stale and expired, each a finding of the rule itself.** A declared name is stale where no target of the rule names it,
no step asks for it, and no import of a module the rule selects that resolves to nothing has it as its name or as a
dotted prefix of it; with several runs, where no run has such an import. It has expired where the name has a module, in
any run, as today. Staleness cannot stay a refusal at the reading of the plan, for it needs the facts: it moves into the
judging, and the two rules recorded as refused for it become findings.

**Left out of the declaration, each staying as it is today:** a relative import; a name that a finder or a `.pth` line may
serve (it is declined, not missing); `from m import x` where `m` is found and has no `x` (the module is there, so nothing
is missing); an import by a computed name (task 96's, which names the place and not the module).

## Question 3: the order of the build

Each about a day, each a pull request that closes on its own. `imports.rs`, `modules.rs` and the import part of `rules.py`
are free again.

1. **Staleness is a finding, made where the rule is judged.** `plan.rs` (`missing_is_named` goes), `judge.rs`
   (`PyRule::faults`), `rules.py` (`read_rule`, `target_faults`). No verdict moves but for the two recorded rules that
   are refused today ("declares a name no condition of the rule has"; one in `imports`, one in `calls`), which become
   findings: both sets recorded again.
   Rows for the three sources of a name (a target, a step, nothing).
2. **The declared import**, as one fail-closed unit: the nine cells above that move, C1's contradiction, staleness asked
   of the imports of the modules selected, expiry for an import's name. `imports.rs` (`Condition::forbids`,
   `Condition::allows`, `faults`), `modules.rs` (what bears a name, said for a declaration), `defined.rs` (the words of an
   expired one), `rules.py` (`Project.import_condition`, `target_faults`). Recorded: a rule for each cell, twice (declared,
   not declared), in `imports`; the cases of `identity` named "a name nothing has" answered again with a declaration
   beside them; `workspace` only if its words move. A sabotage row for each cell and for C1. Through `rule.check()`:
   `test_fail_closed.py`'s criteria of an import that nothing holds, each with the declaration.
3. **The advice.** The cause of an import that nothing holds says "install the package that provides it, or declare it
   missing" where the rule's cells make a declaration settle it, and "allow the name" under `onlyImport(thirdParty())`.
   `modules.rs` (`nowhere`, `INSTALL_OR_CORRECT`), `imports.rs` (`advised`), `rules.py`'s words. This moves the words of
   many recorded findings (`imports`, `identity`, `workspace`, `remedies`, whose remedies are tried: the evaluator's
   `tried` learns to make the declaration). The description's doc of `expectMissing` and `docs/python.md`, with choice C's
   paragraph.
4. **The measurement.** The causes of the seven packages counted again with `wide_rules.py`, each import that nothing
   holds declared from the list the measurement of this spike gives, and the plan's entry. No code but the recorder's.

**What I would leave out of task 92:** choice D (a task of its own, if the owner wants the one measured name closed
without a word); any form of A or B; a builder that takes `expect_missing()` with no name.

## Risk

- C1 rests on the walk having read every folder. It is the same condition the narrow version of task 37 has, with the
  same cases, so nothing new is trusted; but step 2 is where a false pass could enter, and its review wants the
  enforcement lens before code, on the table above.
- Step 3 moves the words of several large sets at once. It is words only, and is kept apart from step 2 so that a
  difference in step 2's recording is a verdict and nothing else.
- The measurement asked first names with `find_spec`, not the engine: a name that a finder serves and no folder holds
  counts as found here and is declined by the engine.
  The one name of the row "installed in both" is the standard library's, which no finder decides.

## Not measured

- The adopter's workspace of the row (32 names, 21 and 1): not on this machine's wide cache; its counts are the row's.
- How many of the 77 names are imported from modules a typical rule selects, rather than from tests and tools: step 4's.
- Whether D's table is small: the standard library's names differ between 3.12 and 3.15 by a few tens, not counted here.
