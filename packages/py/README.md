# eess-py

Rules about Python code, written in Python and judged by [eess](https://github.com/NielsPeter/eess)'s native engine: which module may
import what, what a function must have, what nobody may call. A broken rule fails with the file, the line and what to do.

**Beta.** A fix can turn a run that was wrongly green red in any release; each such change is named in the changelog. Anything else that changes what a rule says is a major version.

It runs on CPython 3.12 to 3.15, on Linux (x64 or arm64, glibc 2.28 or later) and
macOS (arm64), and refuses to judge anywhere else.

## 1. Install it

eess-py is on PyPI. Which command installs it turns on who keeps the environment:

- **uv keeps it from a lock** (the project has a `uv.lock`): `uv add --dev eess-py`. It writes eess-py into the `dev` group of
  `pyproject.toml` and into the lock, so every `uv sync` and `uv run` has it. `uv pip install eess-py` does not last there: the
  next `uv sync` makes the environment what the lock says and removes eess-py again, and the `eess` command with it, with
  no word from eess.
- **CI installs named groups** (`uv sync --group test`): add it to a group that CI installs, `uv add --group test eess-py`.
  `dev` is the one group uv installs unasked, and `--no-dev` and `--no-default-groups` leave it out.
- **The environment is your own** (a venv you made, an image): `pip install eess-py`. Where the project lists what its tests
  need, in a requirements file or in a dependency group that `pip install --group test` reads (pip 25.1 or later), write
  `eess-py` there, so that CI installs it too.

That is all of this section, unless you want a build that is newer than the last release. Such a build is installed from
its wheels, kept in your repository, where uv finds them. This fetches the newest build for every platform with GitHub's `gh`, so that one lock serves the whole team:

```sh
branch=$(gh pr list --repo nielspeter/eess --base eess-py --state merged --limit 1 --json headRefName --jq '.[0].headRefName')
run=$(gh run list --repo nielspeter/eess --branch "$branch" --workflow CI --status success --limit 1 --json databaseId --jq '.[0].databaseId')
mkdir -p vendor/eess
for platform in linux-x64-gnu linux-arm64-gnu darwin-arm64; do
  gh run download "$run" --repo nielspeter/eess --name "native-$platform" --dir "eess-wheels/$platform"
  mv -f "eess-wheels/$platform"/out/*/*.whl vendor/eess/
done
rm -r eess-wheels
```

Name the folder to uv in `pyproject.toml`, in the `[tool.uv]` table:

```toml
[tool.uv]
find-links = ["vendor/eess"]
```

Then add eess-py as a development dependency, and commit `vendor/eess/` and `uv.lock`:

```sh
uv add --dev eess-py
```

It brings `eess`, whose command checks the rules of every dialect of the family, and `eess-binding`, the engine.

For a newer build, empty the folder, fetch again, and tell the lock:
`uv lock --upgrade-package eess-py --upgrade-package eess --upgrade-package eess-binding && uv sync`. `uv run eess --version` says which build runs.

To upgrade a release with pip, name `eess` beside it, `pip install -U eess-py eess`: pip upgrades only the packages it is
named, and a newer engine comes with a newer `eess`.

## 2. Write a rule file

```python
# tools/eess/arch_rules.py
from eess_py import modules, modules_named, project

p = project(".")
RULES = [
    modules(p).that().reside_in("app/**").and_().do_not_reside_in("app/db.py")
    .should().not_import(modules_named("sqlite3"))
    .rule(id="db/one-driver", because="one module owns the database"),
]
```

For a first run, give it something to find (your own project has its own files, and the rule your own folders and names):

```python
# app/api.py
import sqlite3
```

```python
# app/db.py
import sqlite3
```

`reside_in` and `do_not_reside_in` take one glob each; several places are one glob with
braces, `do_not_reside_in("app/{db,migrations}.py")`. `RULES` is a list of rules, or a function that returns one, and it is all that is read.
A rule that would judge nothing fails: one whose glob matches no file, one that names a package nothing installs (declare
one you mean never to install with `.expect_missing("psycopg")`), and a file whose `RULES` is empty.

## 3. Check it

From the project's root, in the environment its own packages are installed in:

```sh
uv run eess check tools/eess/arch_rules.py
```

```
Architecture Violation [1 of 1]

  Rule: db/one-driver — modules that reside in 'app/**' and do not reside in 'app/db.py' should not import modules named 'sqlite3'

  `import sqlite3` imports `sqlite3`, which the rule forbids: modules named 'sqlite3'
  app/api.py:1 — app.api

  > 1 | import sqlite3
  Why: one module owns the database
  Fix: Remove the import, or move what needs it to a module the rule does not select.
```

It exits 1 where a rule fails. Take the import out of `app/api.py` and run again: it exits 0, and says what the verdict
rests on, as "What a green rests on" says below.

```
✓ eess — 1 rule across 1 file · 0 failing (75ms)
  read 3 Python files under `/work/shop`
  imports resolved as Python 3.13 does, with the packages in `.venv/lib/python3.13/site-packages`: every module the files import is found (2)
  `db/one-driver` looked at 1 of the 3 Python files read
```

`--format github` writes annotations, and `--format json` a report for a program.

In CI it is the same command, after the step that installs the project (`uv sync`, with `--group test` where eess-py is in
that group). On GitHub Actions the report is annotations on the lines of the pull request, with no option given. An annotation names its file from the repository's folder (`GITHUB_WORKSPACE`), so a project in a subfolder of its repository is checked from its own root and its findings are still shown on the pull request's files. Run the job on
Linux (x64 or arm64, glibc 2.28 or later, as `ubuntu-latest` is) or on macOS on arm64: the engine has a wheel for those
three, and on any other runner, Windows or an Alpine image among them, eess-py installs and then refuses to judge.

`project(".")` is the folder you run from, so run from the root. To run from anywhere, as an editor may, write
`project(str(Path(__file__).parents[2]))` in the rule file. It is that folder as it is when `project()` is called: an
`os.chdir()` after it changes nothing of what a rule judges. The report writes each path from the folder you stand in by
then.

An import is looked up as Python looks it up: in the project's roots, and in what the environment has installed. The
roots are the folders that installing the project puts on the path (its build backend's layout in `pyproject.toml`; the
project's own folder where nothing installs it), those pytest puts there (its `pythonpath`, and the folder of each test
file and `conftest.py` that a bare `pytest` would collect, read from `testpaths` and the rest of pytest's configuration
as pytest reads it), and those you name: where the program runs with another folder on its path, as a script does with
its own, `project(".", script_dirs=["deploy"])`. `eess check` names the first of them under its summary, each with why
it is one, and counts the rest. A folder you did not expect may be among them:
[Which folders an import is looked up in](https://github.com/NielsPeter/eess/blob/main/docs/python.md#which-folders-an-import-is-looked-up-in)
says what makes it none, and when that is wrong.

`project(".", ignore=["app/generated/**"])` leaves files out, and then no rule sees them.

## 4. Or run it in pytest

```python
# tools/eess/test_arch_rules.py
from arch_rules import RULES

from eess_py import rules_test

test_architecture = rules_test(RULES)
```

```sh
uv add --dev pytest  # where the project has none
uv run pytest tools/eess
```

Each rule is a pytest test of its own, named by its id (`test_architecture[db/one-driver]`), so give each rule an id.
Write the line at the top of the test file, under a name pytest collects (`test_…`): under another name there is no
test, and pytest seldom says so. In a class, write `staticmethod(rules_test(RULES))`.

A passing pytest run does not say what the verdict rests on. `eess check` does, and so does `pytest -rP`, for each rule.
And `eess check` finds what these tests do not: a waiver comment that waives nothing, in a file its rule does not
examine. A project that uses pytest only is not told of it, so run `eess check` in CI too.

Give each folder's rule file, and its helpers, a name of its own: pytest imports a name once, and would judge the first
folder's rules twice and the second's never.

That is all you need. The rest is what else there is, and the
[Python page](https://github.com/NielsPeter/eess/blob/main/docs/python.md) has a set of rules to start from, with what each finds and does not see.

## What a rule is made of

| Part        | What there is                                                                                        |
| ----------- | ---------------------------------------------------------------------------------------------------- |
| a subject   | `modules`, `functions`, `classes`, `calls`, `references`, `except_handlers`, `variables`, `comments` |
| `.that()`   | which of them, by filters joined with `.and_()`                                                      |
| `.should()` | what they must do, by conditions                                                                     |
| a target    | `files("app/**")`, `modules_named("psycopg")`, `stdlib()`, `third_party()`                           |
| its words   | `.rule(id=…, because=…, suggestion=…, docs=…)`, which each report repeats                            |

A rule's words are given by name, and at least one of them:

| Word         | What it is                                                           | Where it is read                                                       |
| ------------ | -------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| `id`         | the rule's name, `db/one-driver`                                     | every report; a waiver and pytest name the rule by it                  |
| `because`    | why the rule holds                                                   | the report's `Why:` line                                               |
| `suggestion` | what to do instead                                                   | the report's `Fix:` line                                               |
| `docs`       | where the rule is written down: a link, or a path in your repository | the report's `Docs:` line, GitHub's annotation, and `docs` in the JSON |
| `imperative` | the line an agent is told, "Do not import sqlite3 outside app/db.py" | no command of Python's yet                                             |

`imperative` is what eess-ts's `explain --format agent` prints for an agent's instructions. Python's `eess` has no such command
(recorded in eess's repository as bug 1099, "a rule's `imperative` is taken in Python and read by no command of Python's"), so in Python the word is kept and shown nowhere.

Your editor lists the filters and the conditions of each subject, for each step is typed: mypy `--strict` and pyright refuse
a chain written in the wrong order, or a step given nothing where it takes a name.

An option you do not want is left out. `None` is refused where it is written, so a setting that is gone stops the rule and does
not weaken it. A function of yours that passes an option on leaves it out too:

```python
def typed(project, refuse_any=None):
    options = {} if refuse_any is None else {"refuse_any": refuse_any}
    return functions(project).should().have_type_hints(**options)
```

## A rule of your own

Where no step says what you mean, say it in a function: it is given one element, and answers `True` or `False`. This is the rule
file of section 2 with such a rule beside its first. It is in `RULES`, for a rule that is only given a name is never judged.

```python
# tools/eess/arch_rules.py
from eess_py import Function, define_condition, each, functions, modules, modules_named, project


def takes_no_flag_by_place(function: Function) -> bool:
    return not any(param.annotation == "bool" and param.kind == "positional-or-keyword" for param in function.params)


p = project(".")
RULES = [
    modules(p).that().reside_in("app/**").and_().do_not_reside_in("app/db.py")
    .should().not_import(modules_named("sqlite3"))
    .rule(id="db/one-driver", because="one module owns the database"),

    functions(p).that().are_public()
    .should().satisfy(define_condition("take a flag by keyword", each(takes_no_flag_by_place, "takes a `bool` by place")))
    .rule(id="api/flags", because="`fetch(url, True)` tells its reader nothing"),
]
```

Each function of the project that yours answers `False` for is a finding. As a filter, it keeps those it answers `True` for:
`.that().satisfy(define_predicate("take a flag", takes_a_flag))`.

What it is given is what the file writes, as text, and not what that means. So `api/flags` finds one function here:

```python
# app/fetch.py
Flag = bool


def fetch(url: str, force: bool = False) -> None: ...  # found
def fetch_by_keyword(url: str, *, force: bool = False) -> None: ...
def fetch_quoted(url: str, force: "bool" = False) -> None: ...  # not seen
def fetch_or_none(url: str, force: bool | None = None) -> None: ...  # not seen
def fetch_alias(url: str, force: Flag = False) -> None: ...  # not seen
```

Ask eess-py's own steps what a name means: `.have_decorator("functools.cache")` follows the file's imports.

- `functions` and `calls` take a function of yours. The `Function` it is given has `name`, `qualname`, `params` (a method's `self` among them),
  `returns`, `is_async`, `in_class`, `path`, `file` and `line`; the `Call` is that of
  [the next section](https://github.com/NielsPeter/eess/blob/main/packages/py/README.md#what-a-call-is-given).
- Your function is asked last, of what eess-py's own filters keep, those written after it too, and once of each.
- Where it cannot judge, it says so: `raise CannotJudge("the default is computed")`. The rule then fails there with those
  words, and nothing waives it.
- Predicates of yours are combined by `and_()`, `or_()` and `not_()`: `.satisfy(and_(public, not_(deprecated)))`. Each is asked in
  the order written, once, and none after the one that decided. A "no" decides `and_()` and a "yes" decides `or_()`, whatever
  another could not judge; where none decides, what could not be judged fails the rule there, and so it does under `not_()`
  ([the guide's example](https://github.com/NielsPeter/eess/blob/main/docs/python.md#predicates-of-your-own-combined)).
- Anything else it raises refuses the rule with an `ArchConfigError` that names the function and what it was given, `sys.exit()` and
  pytest's `skip()` too. So does an answer that is neither `True` nor `False`. No rule passes because its function did not finish.
- Your function may judge another rule, by its `.violations()`. That rule is none of the file's, so `eess check` neither counts nor
  reports it. It reads the project a second time, and holds both.

### What a call is given

`.call(…)` says which function a call is of, and follows the file's imports. What the call gives it is for a function of yours to
judge. These two rules say "`subprocess.run` says `check=`" and "the store is read as the role `clerk`":

```python
# tools/eess/call_rules.py
from eess_py import Call, CannotJudge, calls, define_condition, each, project


def says_check(call: Call) -> bool:
    if any(argument.name == "check" for argument in call.arguments):
        return True
    if any(argument.kind == "var-keyword" for argument in call.arguments):
        raise CannotJudge("its keywords come from a `**`: write `check=` beside it")
    return False


def is_read_as_the_clerk(call: Call) -> bool:
    for at, argument in enumerate(call.arguments):
        if argument.name == "role" or (at == 0 and argument.kind == "positional"):
            return argument.value == '"clerk"'
    if any(argument.kind.startswith("var-") for argument in call.arguments):
        raise CannotJudge("its role comes from a `*` or a `**`: write it out")
    return False


p = project(".")
RULES = [
    calls(p).that().call("subprocess.run")
    .should().satisfy(define_condition("say `check=`", each(says_check, "does not say `check=`")))
    .rule(id="process/says-check", because="a command that failed goes unseen"),

    calls(p).that().call("app.db.store.fetch")
    .should().satisfy(define_condition("be read as the role `clerk`", each(is_read_as_the_clerk, "is not read as the role `clerk`")))
    .rule(id="store/clerk", because="another role may write"),
]
```

```python
# app/jobs.py
from subprocess import run

from app.db import store

ROLE = "clerk"
OPTIONS = {"check": True}

run(["sync"], check=True)
run(["sync"])  # found
run(["sync"], **OPTIONS)  # found: what `OPTIONS` holds is not looked up, so nobody can judge it
store.fetch("clerk", "select price from item")
store.fetch(query="select price from item", role="clerk")
store.fetch("owner", "select price from item")  # found
store.fetch(query="clerk", role="owner")  # found
store.fetch(ROLE, "select price from item")  # found: what `ROLE` holds is not looked up
```

A `Call` has `arguments`, `path`, `file` and `line`. Each argument, in the order written, has a `name` (its keyword; `None` for one
given by its place, and for `*rest` and `**more`), a `value` (the text of the expression, a string with its quotes) and a `kind`:
`positional`, `keyword`, `var-positional` for `*rest`, `var-keyword` for `**more`. An argument may be given by its place in one call
and by its name in another, so ask for both. What a `**more` holds no file says: `CannotJudge` fails the rule there, and nothing
waives it. [The guide](https://github.com/NielsPeter/eess/blob/main/docs/python.md#what-a-call-is-given) says what to ask in a filter.

## Judging a rule yourself

A rule is judged only by one of three calls. `eess check` and `rules_test(RULES)` make it for you.

- `.check()` raises `ArchRuleError`, an `AssertionError` whose message is the report.
- `.warn()` warns the report (an `ArchWarning`), and raises only for what no warning may pass.
- `.violations()` returns the findings, with how many subjects were examined (`.examined`) and what that rests on
  (`.notes`), and fails nothing.

To do more than judge, write the test yourself. It is also the form for a hook that reads the `ArchRuleError`, for what
`rules_test` raises is pytest's own failure:

```python
import pytest
from arch_rules import RULES

from eess_py import rules_of


@pytest.mark.parametrize("rule", rules_of(RULES), ids=lambda rule: rule.id or repr(rule))
def test_architecture(rule):
    rule.check()
```

`rules_of` refuses an empty `RULES`, which pytest would pass. The `.check()` is then yours to forget. Where the text shows
that a rule is left, eess-py raises a `TypeError` on that line (a name that starts with `_` says it is meant). `rule.check`
without its parentheses, a rule put in a list or returned and then left, and `.violations()` that nothing reads, pass.

Under unittest, loop over `rules_of(RULES)` in a test, with a `self.subTest(rule=rule.id)` around each `rule.check()`.

## What a green rests on

A rule can pass because the code is right, or because the rule saw little of it. After its summary `eess check` says:

- which folder was read, how many Python files it holds, and what was left out of it. A folder left out that holds more
  than 100,000 entries is not counted, and says so: "left out `web/node_modules` (node_modules, which is not the
  project's source, more than 100000 entries, not counted)";
- what holds Python and is no `.py` file, which eess-py does not read: a notebook, a Cython source (`.pyx`), a `.pyw` file,
  and a script with no suffix whose first line names Python. Each kind is counted, with its first three files. No rule judges
  them ([Which files it reads](https://github.com/NielsPeter/eess/blob/main/docs/python.md#what-eess-py-judges));
- the environment the rules were judged in, and which of the modules the files import it does not hold. An import of a package
  that is not installed cannot always be judged, so run the rules where all of them are;
- the folders the project's own modules are imported from, its roots: the first of them each with why it is one, the
  rest counted. A folder you did not name may be among them, by how the project is installed or by what a bare `pytest`
  would collect;
- how much each rule looked at, the smallest part first. It is said on every run and is no warning: a rule about one
  module looks at 1 of the files read, and that is right. Read it against what the rule's globs should match: nothing, or
  fewer files than that, is a filter that is too narrow. A run of more than eight rules names eight at most, those that
  looked at the smallest part, and not one that looked at everything or at nothing. With hundreds of rules that cannot tell
  you which rule shrank: compare the JSON of two runs, as below;
- which of the names the rules ask for no source confirms. A misspelling of one would pass, so read them once;
- of how many variables a rule asks no hint.

```
✓ eess — 2 rules across 1 file · 0 failing (31ms)
  read 489 Python files under `/work/shop`; left out `.nox` (a hidden folder, 12 Python files)
  imports resolved as Python 3.13 does, with the packages in `.venv/lib/python3.13/site-packages`: every module the files import is found (214)
  the project's modules are imported from 2 folders (its roots): `src` (`pyproject.toml`'s build backend, hatchling, finds `shop` under `src`), `tests` (pytest's prepend rule, run from `.`, for `tests/conftest.py`)
  what each rule looked at:
    10 of the 489 Python files read: `one-config`
    all 4120 calls, in 301 of the 489 Python files read: `no-utcnow`
  not checked, so that a misspelling would pass: whether `datetime.datetime` has a `utcnow`
```

`--format json` has them as the document's `notes`, each `{"text", "warns"}`, and beside them `rules`, how much each rule
looked at (`{"rule", "ruleId", "examined", "of", "unit"}`; `sides`, each `{"label", "count"}`, of a rule that compares
two, as `correspondence()` does; and `declaredMissing`, each text the rule declares missing with how
often a condition let an import by on it, where the rule declares any), after the `violations`. Write the counts of each run to
a file, and `diff` the two after an upgrade or a change of folders:

```bash
eess check --format json arch_rules.py | jq -r '.rules[] | "\(.examined)\t\(.ruleId // .rule)"' | sort -k2 > now.txt
```

In `--format github` they are lines of the log, and one that
`warns` is an annotation. A rule that fails or warns says them after its report. `.violations().notes` are those of its rule,
as in the JSON.

## Waiving a finding

- **On its line:** `# eess-exclude db/one-driver: why it is right here`, alone on the line above. At the end of a line of code it
  waives the line below, not its own. A decorated function is found at its first decorator: write it there, or above the `def`.
  For several lines, `# eess-exclude-start db/one-driver: why` above them and `# eess-exclude-end` below. The run lists
  each finding a comment waived. A waiver with no reason turns nothing green: the rule fails on the waiver itself, until
  it says why. A waiver that waives nothing is an error of the rule it names, at the comment's line: it would excuse the next
  finding written under it. Take the comment out with the fix. `eess check` says it in every file of the project; under
  pytest each rule is judged alone, and says it in the files where it examined something. So run `eess check` in CI
  too: it names a comment in a file that no rule looks at any more. Two rules that share one id
  are judged together by `eess check`, where a waiver that one of them uses is in use for the other; under pytest, over a
  file that both examine, each says that the other's waives nothing: give each an id of its own there, and do not delete the comment.
  Nor where the finding is there under one Python and not under another: run the rules in one job of a test matrix. A
  comment left over that hides a finding already is not said: read the run's list of what comments waived once, for a
  finding nobody decided to waive.
- **In the rule:** `.excluding("app.legacy")` waives the findings whose element, file or message is exactly that text. A module
  is written by its dotted name. `.excluding(pattern(r"_pb2\.py$", "i"))` waives those that hold the pattern: an ECMAScript
  regular expression with its flags, as in every language a rule is written in, so not a compiled `re.Pattern`. What Python's
  `re` reads otherwise (`(?P<name>…)`, `(?i)`, `\Z`, a backreference) is refused where it is written, with what to write, and
  `\d`, `\w` and `\b` know ASCII alone. An exclusion that matches no finding fails the rule,
  for it would waive the next finding it matches. What it is for may still be in the code, and the rule no longer look at it
  (the finding says how much it examined): mend the rule then, and keep the exclusion. Else take it out. Where it is in use for another rule of the same id,
  `eess check` sees both and says nothing; where only some projects have the finding, declare it with the reason:
  `silent("app.worker", "only the api has a worker")`. Without the reason, which mypy and pyright ask for, it is judged as
  any other. A rule whose every finding is waived so fails, unless it says
  `.expect_all_excluded()`.

## What it cannot judge

A line eess-py cannot judge fails the rule, and nothing waives it. Most often it is an import of a package that is not
installed where the rules run, or a file that does not parse. Install it, or correct the file. A rule it cannot judge at all is
refused with an `ArchConfigError` that gives the reason.

What eess-py does not look at is another matter, and nothing is said of it: it judges your project as its source is written.
An import by a computed name (`importlib.import_module(name)`, a `pytest_plugins` that is put together), the putting of a module into `sys.modules` under another name, a name a
module gives itself by `globals()` or `setattr`, and code run by `exec()` or `eval()` from a text are passed over
([What eess-py judges](https://github.com/NielsPeter/eess/blob/main/docs/python.md#what-eess-py-judges)).

## A uv workspace of several members

Install every member (`uv sync --all-packages --all-extras`), and say how their tests run: `project(".", runs="members")`, each member's in a
run of pytest of its own, or `runs="together"`. Each file is then judged with the import paths of each run that collects it.
Where the project's configuration says otherwise, the run says so beside its verdict.

A module a rule names is looked for in the runs of the members whose files the rule's globs select. So a rule over `a/**` that `a` may not use
`b`'s `only_b` says that only the run of `b` finds it. Declare it: `.expect_missing("only_b")`. An import of it in `a` is found
all the same.

## Many rules, one read

A project's rules share one read of its files, checked against the disk before each rule. `p.clear()` forgets it.

## Building the wheels yourself

From a checkout of eess, with the Rust toolchain of `native/rust-toolchain.toml` and maturin, for this machine only:

```sh
python3 native/crates/eess-seam-python/wheels.py --profile binding-quick --only platform --only py --preview --out dist/py
```

`--preview` gives each build a version of its own. Without it uv takes the one it has in its cache.

## License

MIT
