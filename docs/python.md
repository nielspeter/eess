# Python dialect: `eess-py`

Rules about Python code, written in Python, on PyPI as `eess-py`. **Beta.** A fix can turn a run that was wrongly green red in any release; each such change is named in the changelog. Anything else that changes what a rule says is a major version.

Start with the [README](https://github.com/NielsPeter/eess/blob/main/packages/py/README.md): it takes you from nothing to a rule that fails, in `eess check` and in pytest. This page is what comes next: a set of rules to start from, and what each finds and does not see. What no step says, a function of your own does ([A rule of your own](https://github.com/NielsPeter/eess/blob/main/packages/py/README.md#a-rule-of-your-own)).

The family's other dialects are written in Python too: a first rule of each is under [The other dialects, in Python](#the-other-dialects-in-python), and what Python does not take is under [What a Python host refuses](#what-a-python-host-refuses).

## A set to start from

```python
# tools/eess/arch_rules.py
from eess_py import calls, comments, except_handlers, files, functions, modules, modules_named, project, references, stdlib, variables

p = project(".")
app = "app/**"

RULES = [
    modules(p).that().reside_in(app).and_().do_not_reside_in("app/db.py")
    .should().not_import(modules_named("sqlite3"))
    .rule(id="one-driver", because="one module owns the database"),

    modules(p).that().reside_in("app/domain/**")
    .should().only_import(files("app/domain/**"), stdlib())
    .rule(id="domain-alone", because="the domain is tested without a framework"),

    modules(p).that().reside_in(app)
    .should().be_free_of_cycles(ignoring="deferred-imports")
    .rule(id="no-cycles", because="a cycle breaks on whichever module is imported first"),

    references(p).that().reside_in(app).and_().do_not_reside_in("app/config.py")
    .should().not_read("os.environ", "os.getenv")
    .rule(id="one-config", because="settings are read and checked in one place"),

    calls(p).that().reside_in(app)
    .should().not_call("datetime.datetime.utcnow", "print")
    .rule(id="banned-calls", because="utcnow() gives a time without its zone, and print() is not our log"),

    except_handlers(p).that().reside_in(app).and_().catch_broadly()
    .should().not_be_silent()
    .rule(id="no-silent-handler", because="a swallowed error is found by a customer"),

    except_handlers(p).that().reside_in("app/domain/**").and_().catch_broadly()
    .should().not_exist()
    .rule(id="no-broad-handler", because="the domain names the errors it has an answer to"),

    functions(p).that().reside_in(app).and_().are_public()
    .should().have_type_hints()
    .rule(id="typed-functions", because="mypy checks no body whose function has no hint"),

    variables(p).that().reside_in(app).and_().are_class_fields()
    .should().have_type_hints()
    .rule(id="typed-fields", because="a field without a hint is no field of a dataclass or a pydantic model"),

    comments(p).that().reside_in(app).and_().are_type_ignores()
    .should().have_a_reason()
    .rule(id="ignores-say-why", because="the next reader must know when it can go"),
]
```

Write your own folders and names in it, and take out the rules you do not want. The first run tells you what is left to settle, for a rule that would judge nothing fails:

- a glob that matches no file, in `do_not_reside_in` too: you have no `app/config.py`, or no `app/domain/`;
- nothing for the rule to look at, such as a project with no `# type: ignore`. End that rule's chain with `.expect_empty()`; when the first one comes, the rule fails and tells you to take it out again.

A glob is read as eess-ts and eess-md read theirs, which is not always as `fnmatch` does: `[^_]*` is "a name that does not begin with an underscore", and `[!_]*` is not, for there `!` is one of the characters the name may begin with.

```sh
uv run eess check tools/eess/arch_rules.py
```

`reside_in` and `do_not_reside_in` take one glob each: a second one is Python's own `TypeError`. Several places are one glob with braces, which saves a chain of `.and_().do_not_reside_in(…)`: `do_not_reside_in("app/{db,migrations}.py")` is both files, and `reside_in("{app,jobs}/**")` both folders. In `reside_in`, and in `files(…)` that `not_import` forbids, each place in the braces must match a file: with no `jobs/` in the project the rule fails, and says which place matches nothing and what has a name near it. The ending of a file is not asked: `*.{py,pyi}` is whichever there is. Where a folder may be missing in one of the projects that share the rule, write the group, `@(app|jobs)/**`: its names are not asked, so one that is misspelt is not told.

A rule's words are `.rule()`'s, each given by name: `id`, `because` (the report's `Why:`), `suggestion` (its `Fix:`) and `docs`, where the rule is written down, a link or a path in your repository. `docs` is the report's `Docs:` line, it is in GitHub's annotation and in the JSON, and it is what makes a failure point at the sentence of your own documents that the rule rests on:

```python
modules(p).that().reside_in(app).and_().do_not_reside_in("app/db.py")
.should().not_import(modules_named("sqlite3"))
.rule(id="one-driver", because="one module owns the database", docs="docs/architecture.md#the-database")
```

`imperative` is taken too, the line an agent is told, and no command of Python's reads it yet ([bug 1099](../work/bugs/1099-a-rules-imperative-is-taken-in-python-and-read-by-no-command-of-pythons.md)).

## Where the rules run

In the environment your code runs in: eess-py looks up each import where that interpreter would. Install every package the project imports, the optional ones too, for a rule cannot tell what an uninstalled package is. `eess check` says under its summary which environment that was, which imports it holds nothing for, and which folders it left out.

- A package a rule names and nothing installs fails the rule, and so does an import of a package that nothing installs: eess-py cannot tell whose it is. Install it. Where no environment that runs these rules has it (a driver for another platform, an optional backend), declare it: `.expect_missing("psycopg")`. See "Declaring a package missing" below.
- That Python reads your files too, by its own grammar: `class Box[T = int]` is a syntax error for 3.12 and not for 3.13. The finding names the version, so run the rules by the Python the code is written for.
- `PYTHONPATH` is not read, nor a path that a `conftest.py` adds. Name such a folder: `project(".", script_dirs=["scripts"])`.
- What a build generates has to be there before the rules run.
- Where a script or a coding agent edits and runs again within a second, set `PYTHONDONTWRITEBYTECODE=1`. Python can miss an edit that fast in a module it imports: a helper of the rule file, or the rule file itself under pytest.
- A run right after a change costs what any run costs. A file's time is not trusted until it is two seconds old, so for those two seconds each rule compares the file with what was read of it: a second change within the clock's grain is never missed.

## Which folders an import is looked up in

`from catalog import titles` means what the folders on Python's path make of it, and no source file says which folders those are: how the project is installed and how its tests are run decide it. eess-py derives them from the project's own configuration, and `eess check` names the first of them under its summary, each with why it is one, and counts the rest. They are the project's roots. It reads:

- what installing the project puts on the path: the build backend in `pyproject.toml` and its layout (uv_build, hatchling, setuptools with its `setup.cfg`, flit, pdm, poetry, maturin), for the project, each member of a uv workspace and each editable path under `[tool.uv.sources]`. Where nothing installs the project, its folder is a root, as it is for `python -m` run there;
- what pytest puts on the path: its `pythonpath`, and, in its `prepend` import mode (the default) or `append`, the first folder up without an `__init__.py` from each test file and `conftest.py` that a bare `pytest` would collect. Which files those are is read as pytest reads it, from `testpaths`, `python_files`, `norecursedirs` and the `--ignore`, `--ignore-glob` and `--import-mode` of `addopts`, in `pytest.toml`, `pytest.ini`, `pyproject.toml`, `tox.ini` or `setup.cfg`;
- the folders you name in `script_dirs`.

It does not read `PYTHONPATH`, what is typed after `pytest` on a command line, or what a `conftest.py` does to `sys.path`.

So a folder that nobody named can be a root. Here the tests are run as `pytest tests`, which no file says, and a script in another folder has a name that pytest collects:

```python
# catalog/__init__.py
```

```python
# catalog/titles.py
def of(book):
    return book.title()
```

```python
# jobs/catalog.py
print("rebuilt")
```

```python
# jobs/load_test.py
print("fast")
```

```python
# tests/test_titles.py
from catalog import titles


def test_title():
    assert titles.of("emma") == "Emma"
```

```python
# rules.py
from eess_py import modules, modules_named, project

RULES = [
    modules(project(".")).that().reside_in("tests/**").should().not_import(modules_named("sqlite3"))
    .rule(id="tests/no-database", because="the tests use no database"),
]
```

```sh
eess check rules.py
```

```
Architecture Violation [1 of 1]

  Rule: tests/no-database — modules that reside in 'tests/**' should not import modules named 'sqlite3'

  what `from catalog import titles` imports is not known: it is `catalog/titles.py` or `jobs/catalog.py` (which binds no `titles`), by which root comes first: `.` (the project folder: nothing installs the project, so it runs from here (`python -m`)) or `jobs` (pytest's prepend rule, run from `.`, for `jobs/load_test.py`: the first folder up from it without `__init__.py`)
  tests/test_titles.py:2 — test_titles
…
  Fix: Give the modules names of their own. https://github.com/NielsPeter/eess/blob/main/docs/python.md#which-folders-an-import-is-looked-up-in says what undoes a root, and when not to. No waiver applies to this.

✗ eess — 1 rule across 1 file · 1 of 1 rule failing · 1 violation (111ms)
…
  the project's modules are imported from 3 folders (its roots): `.` (the project folder), `jobs` (pytest's prepend rule, run from `.`, for `jobs/load_test.py`), `tests` (pytest's prepend rule, run from `.`, for `tests/test_titles.py`)
…
```

A bare `pytest` would collect `jobs/load_test.py`, and to import it puts `jobs` first on the path, where `catalog` is the script. The finding names the two roots and why each is one. Its `Fix:` is what is right however your code is run, a name of its own for one of the two modules, and it names this page for the rest.

A folder can also be made no root, where it became one. The finding does not say how, for whether it is right depends on how your code is run, which eess-py does not know. Done where it is wrong, a test no longer runs, or a rule judges another import than the one Python makes, and passes.

**It is wrong, whichever row below you follow, where:**

- any file of the folder is run as a script and imports a module beside it, not only the file the finding names: Python looks in the script's own folder first, root or not, and the rules would then judge another module than the one it loads;
- the folder is hidden, or inside a hidden one, and holds no `__init__.py`: it is read only because it is a root, and no rule judges its files any more. The run lists it as left out;
- a test needs it: pytest no longer reads the test, or the test no longer finds what it imports.

| The folder is a root because                                          | What undoes it                                                                                               |
| --------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| pytest collects a test file or a `conftest.py` in it                  | Name the folders of your tests in pytest's `testpaths`, or give the file a name that pytest does not collect |
| pytest's `pythonpath` names it                                        | Take it out of `pythonpath`                                                                                  |
| `script_dirs` in the rule file names it                               | Take it out of `script_dirs`                                                                                 |
| installing the project puts it there, or nothing installs the project | Nothing: it is how the project is laid out                                                                   |

A folder that is a root for two reasons is one until both are undone. A `conftest.py` over a folder in `testpaths` is loaded all the same, so its folder stays a root.

Here `jobs/load_test.py` is no test, and nothing in `jobs` imports a module beside it, so to name the tests' folder is right:

```toml
# pyproject.toml
[tool.pytest.ini_options]
testpaths = ["tests"]
```

```sh
eess check rules.py
```

```
✓ eess — 1 rule across 1 file · 0 failing (93ms)
…
  the project's modules are imported from 2 folders (its roots): `.` (the project folder), `tests` (pytest's prepend rule, run from `.`, for `tests/test_titles.py`)
…
```

## Declaring a package missing

`.expect_missing("MySQLdb")` says that no environment that runs these rules holds `MySQLdb`. It does two things. A target or a step of the rule may name it (`modules_named("MySQLdb")`) without the rule failing as one that names nothing. And an import of it, or of a module under it, in the modules the rule selects is judged by its name instead of being "not known":

| the rule                                                          | `import MySQLdb`, declared                                                                                                                                                    |
| ----------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `not_import(modules_named("MySQLdb"))`                            | found: the rule forbids it                                                                                                                                                    |
| `not_import(modules_named("subprocess"))`, `not_import(stdlib())` | passes: it is neither                                                                                                                                                         |
| `not_import(third_party())`                                       | found: what nothing holds and is no file of yours is somebody else's                                                                                                          |
| `only_import(modules_named("MySQLdb", …))`                        | passes: the rule allows the name                                                                                                                                              |
| `only_import(stdlib())`, `only_import(files("app/**"))`           | found: it is none of what the rule allows                                                                                                                                     |
| `not_import(files("app/secret/**"))`                              | still not known: a file is what the rule forbids, and no name says where a file lies. Give the folder the module is imported from as a root, or forbid the module by its name |
| `only_import(third_party())`                                      | still not known: allow the name too, `only_import(third_party(), modules_named("MySQLdb"))`                                                                                   |

`from MySQLdb import cursors` is judged as `MySQLdb` and as `MySQLdb.cursors`. A rule that let an import by on a declaration says so beside its verdict, with a count, and in `--format json` on its entry in `rules` (`declaredMissing`).

**What cannot be declared.** Only a name whose first part nothing holds. Not what a package that is installed gives as it runs (`six.moves.urllib`), and not a name a file of your project has: that file is missing only because its folder is no root.

**A declaration that declares nothing is a finding of the rule itself**, which no `.warn()`, exclusion or baseline lowers, and it settles nothing while it stands:

- it has **expired**: the name has a module now, or a folder of that name is on the path;
- it is **stale**: no target, no step and no import of the modules selected is of the name;
- it is **contradicted**: a file of the project bears the name (the finding names it);
- it declares **what cannot be missing**: the name's first part is found.

**Where one Python has the module and another does not**, the rule file is Python and may say so:

```python
import sys

from eess_py import modules, project, stdlib

rule = modules(project()).that().reside_in("app/**").should().not_import(stdlib())
if sys.version_info < (3, 14):
    rule = rule.expect_missing("annotationlib")
rule.check()
```

Write the condition from what you know (a version, a platform), never from the fact itself: `if importlib.util.find_spec("MySQLdb") is None` declares the package missing exactly where it is missing, so the declaration can never expire and the rule can never tell an environment that was not installed from one that is meant to lack it.

### A folder that is not there yet, or no longer

`not_import(files("app/legacy/**"))` fails where no file is under `app/legacy`: the glob may be misspelt. Where it is right, declare it by the glob as the rule has it:

```python
from eess_py import files, modules, project

p = project()
modules(p).should().not_import(files("app/legacy/**")).expect_missing("app/legacy/**").check()
modules(p).should().not_import(files("app/v1/**")).expect_missing("app/v1/**", not_="app/v2").check()
```

It turns nothing off: an import of a file that comes to be there is found. A wrong declaration fails the rule, and nothing lowers that:

- it is **stale**: no `files()` of the rule has the glob;
- it has **expired**: a file of the project meets it, or it names a folder that is there and nothing in it (`**/infra`, where `**/infra/**` is meant). For a folder that a build makes, run the build before the rules, in a fresh clone too: no text is right both with the files and without them;
- it is **written from another folder**: `src/shop/legacy/db.py` is there, and the rule and the declaration say `legacy/**`. A glob is read from the project's root, so the rule reaches none of it: write `src/shop/legacy/**`. If another folder of that name may be there, say so, `not_="src/shop/legacy/**"`, or `not_="**/legacy/**"` for any of them;
- it has a **near name**: `app/infra` is there, and the rule and the declaration say `app/infar/**`. Correct both, or say with `not_` that the other is something else, a name or a list of names.

It is asked of the files that eess-py reads. A folder that the walk leaves out is not looked into, for another checkout may not have it. A glob that is at fault itself is red declared or not: `app/infra` for what is in the folder, and `shop/legacy/**`, written from the source root `src` as an import is, for `src/shop/legacy/**`.

One place in braces cannot be declared, as in `files("app/{db,old}/**")`: write it as a glob of its own, `files("app/db/**", "app/old/**")`, and declare that.

Each run lists what the rules in `RULES` declare: ``the rules declare missing: `app/legacy/**` (`app/no-legacy`)``. A rule that ends in `.check()` in the rule file is judged as the file is read, and is not in the list.

Some mistakes it cannot tell:

- **A wrong name with nothing close to it.** Your folder is `app/store` and you ban `files("app/persistence/**")`. The rule is red until you declare it, and quiet for good after. Before you declare, find the file that the rule's reason is about.
- **A folder that a build makes.** Where it was built eess-py reads it, and a declaration has expired; in a fresh clone the glob is dead without one. Build first, then run the rules.
- **A folder left over on your machine** makes a ban look alive. A fresh clone in CI has none, so what CI says counts.

A function that makes rules for several projects cannot have one fixed declaration for them all. Take the list as an argument, and hand it on: `.expect_missing(*missing)`.

## What eess-py judges

Your project as its source is written. What a name is, and which module an import names, are read from the statements of your files: an import, an assignment, a definition, `__all__`, a module's `__getattr__`. Nothing is run. So code that changes itself while it runs is passed over, with no finding and no word of doubt, as eess-ts passes over the same in TypeScript ([ADR-026](https://github.com/NielsPeter/eess/blob/main/adr/026-eess-py-reads-its-environment-from-the-interpreter.md), clause 7):

```python
# app/plugins/__init__.py
globals()["__package__"] = "app.core"  # not seen: the relative imports below are read from `app.plugins`
from . import loader
```

```python
# app/compat.py
import json
import sys

sys.modules["app.fastjson"] = json  # not seen: to a rule, `import app.fastjson` names a module that nothing holds
```

```python
# app/loader.py
import importlib


def load(name):
    return importlib.import_module(name)  # not seen: no import, whatever `name` is


importlib.import_module("app.core.loader", None)  # an import of `app.core.loader`: the name is written out
```

`requests.packages.urllib3` is of the second kind: `requests` registers `urllib3` under that name as it loads. The registration is not seen, so a rule about `urllib3` does not find `from requests.packages import urllib3`. It does not pass either: to eess-py that import names what no file holds, and the rule fails with "not known" until the import is written `import urllib3`.

The same holds for a name that a module gives itself by `globals()`, `setattr` or `exec`, for a name that one module sets on another (`pkg.util = 1`), and for a package that changes its own `__path__`. Of `__path__` two forms are read, the ones Python documents for a package spread over several folders: `__path__ = pkgutil.extend_path(__path__, __name__)` and `pkg_resources.declare_namespace(__name__)`.

Two things follow:

- A rule that names what a module makes only as it runs (`.not_call("app.registry.made_by_globals")`) finds no such name in the source, and fails as a rule that names nothing does. Where that is meant, say so: `.expect_missing("app.registry.made_by_globals")`.
- A rule against cycles reads the imports that are written. It does not say whether Python gets through loading the project.

An import by a name that is written out is an import: `__import__("app.db", globals(), locals(), [], 0)` and `importlib.import_module(".db", "app")` import `app.db`, and `__import__("app", fromlist=["db"])` is read as `from app import db`, for Python loads `app.db` for it. Where the name is written and the rest is not (`importlib.import_module(".db", package)`, a `fromlist` that is a variable, a `level` other than `0`), which module it is is not known, and the rule fails.

**`pytest_plugins` is an import of each module it names**, for pytest imports them once it has imported the file. It is read wherever a module gives it texts in its own code: one text, which pytest parts at its commas, or a list or a tuple of texts. A finding stands at the line of the statement and shows the name.

```python
# billing/tests/conftest.py
pytest_plugins = ["shop.fixtures", "pytester"]  # imports `shop.fixtures`, and pytest's own `_pytest.pytester`
```

A list of which any part is computed is passed over whole, as a computed name given to `import_module` is. A name that no module bears fails the rule as "not known". It may be the name that an installed plugin registers with pytest, and not a module's (`helpers_namespace`). Then take it out of the list, for pytest loads every installed plugin by itself. Where your project turns that off (`PYTEST_DISABLE_PLUGIN_AUTOLOAD`, or `--disable-plugin-autoload`), write the plugin's module in its place: without it the plugin would be gone. To a rule against cycles these imports are made later than the file's own statements, so `ignoring="deferred-imports"` leaves them out.

What is still said, as a finding that nothing waives, is what is missing or left open by the source itself: a package that is not installed, a file that does not parse, a name bound in a `try` and again in its `except`, an `__all__` that is put together, two roots that hold a module of one name, and a name that comes from a module of your own that is not read (one that does not parse, or is not UTF-8), by an import of the name or by a `*` import. One thing is not followed there: a `*` import of a module that is not read is not taken to give `__package__`, though an `__all__` that nobody could read may list it, so the relative imports after it are read from the module's own package. The unread file fails the rules itself.

A rule that a project can switch on to flag such code, so that it is seen where it is not wanted, is planned for after the first release.

**Which files it reads.** The `.py` files. Four kinds of file hold Python too and are judged by no rule: a notebook (`.ipynb`), a Cython source (`.pyx`), a `.pyw` file, and a script whose name has no suffix and whose first line names Python (`#!/usr/bin/env python3`). `eess check` names them under its summary, for a rule is green over what it did not read, and with them a file with no suffix that cannot be read, which may be such a script:

```
✓ eess — 1 rule across 1 file · 0 failing (75ms)
  read 57 Python files under `/work/shop`; not read, for eess-py reads only `.py` files: 2 notebooks (`docs/prices.ipynb`, `docs/stock.ipynb`), 1 script whose first line names Python (`bin/import-orders`)
```

A rule about nothing but such files fails, one of `.should().not_exist()` too: `reside_in("bin/**")` where `bin/` holds only `import-orders`. To have a script judged, name it `import-orders.py`, or keep its code in a module of your project and let the script import that. What no rule is to judge, leave out: `project(".", ignore=["docs/**/*.ipynb"])`, and the run counts it. That quiets the note alone: a rule that nothing is in the folder still fails, and a glob that ends in `.py` is its way out. Nothing is said of a stub (`.pyi`), which Python never runs, of a script with another suffix, or of one whose first line does not name Python (`#!/usr/bin/env -S uv run --script`). A first line names Python where the word `python` stands anywhere in it, so a shell script that begins `#!/bin/sh /opt/python/run` is named too. Nor is anything said of a script in a folder that the walk leaves out, a hidden one such as `.tools/`: a rule that nothing is there passes over it ([bug 1220](../work/bugs/1220-eess-py-judges-no-script-whose-name-has-no-suffix.md)).

## What each rule finds

In the examples a finding stands on each line marked `found`, and on no other. A line marked `not seen` does what the rule forbids, and passes.

What holds for all of them: a name is followed through its imports, through `as` and an assignment, and through the project's own modules. A name that is given what `importlib.import_module` or `__import__` returns, with the module's name written out, is the module, as `import m as k` binds it: after `k = importlib.import_module("os")`, `k.getenv()` is `os.getenv`. Which function the call is of is asked as for an import, through `as` and an assignment (`load = importlib.import_module`, then `k = load("os")`). It is not followed through what an object, a list or a dict holds, through a parameter, through what any other call returns, or through a text: a module that a function of yours returns, one stored on an object, and one passed as an argument are not seen. What is taken of such a call in the call's own expression is a name of the module too, where it is called or read: `__import__("os").system()` is `os.system`, `importlib.import_module("os").getenv()` is `os.getenv`, and a decorator written so with no call of its own (`@__import__("functools").cache`) is a call of `functools.cache`. For `have_decorator`, what an `except` clause names, a class's bases and the call that gives a variable its value it is no name, as before: of the first two the rule says so and fails, and the other two are read as any expression is. Where the call writes the module's name and not the rest (the package of a relative name that is no text, a `level`, a `fromlist` that is no list of names), what is taken of it is not known and the rule fails, as a rule of imports does for the same call: whatever is taken, `k.__file__` too. Such a name read with nothing taken of it (`print(k)`) fails a rule that forbids a module, for which module it is is what that rule asks, and is nothing to a rule that forbids no module. `__import__("os", fromlist=names)`, of a name with no dot, is `os` whatever the list holds. A call given a name that is computed (`import_module(name)`) says no module, and is nothing. Three forms that no project we read has are not seen, and pass: a rule of imports over `__import__("os")` beside such a `*` import ([bug 1058](../work/bugs/1058-a-rule-of-imports-passes-over-a-call-that-imports-by-name-beside-a-star-import.md)), what is taken of `(k := importlib.import_module("m"))` in the same expression ([bug 1060](../work/bugs/1060-what-is-taken-of-a-named-expression-that-imports-by-name-passes.md)), and the annotation `__import__("typing").Any` under `refuse_any` ([bug 1061](../work/bugs/1061-an-annotation-taken-of-a-call-that-imports-typing-is-not-read-as-any.md)). Where a `*` import that eess-py does not read through (of a module of the standard library, of one that is not installed, of one whose `__all__` is put together) may bind `__import__` or `import_module` to something else, a rule that forbids what would be taken of that module fails too and says so, as for any builtin that is called in such a file. These are the common forms, not every one.

### `one-driver`

Who may import what.

```python
# app/api.py
import sqlite3  # found
from sqlite3 import connect  # found
import importlib

importlib.import_module("sqlite3")  # found
name = "sqlite3"
importlib.import_module(name)  # not seen: the name is computed


def lazily():
    import sqlite3  # found


import importlib.resources
import sys

importlib.resources.files("sqlite3")  # not seen
sys.modules["sqlite3"]  # not seen
getattr(importlib, "import_module")("sqlite3")  # not seen
exec("import sqlite3")  # not seen
```

```python
# app/through.py
from app.db import sqlite3  # not seen
```

```python
# app/tests/conftest.py
pytest_plugins = ["sqlite3"]  # found
```

```python
# app/db.py
import sqlite3
```

What `app/through.py` does is why a driver is best kept behind functions: a rule about `sqlite3` sees who imports it, not who is handed it.

### `domain-alone`

What a folder may import, and nothing else. A package that no environment holds is found too: what it is, is not known.

```python
# app/domain/order.py
import decimal
from app.domain import money
from app import api  # found
import pytest  # found
```

```python
# app/domain/money.py
import urllib

urllib.request.urlopen("http://localhost")  # not seen: `urllib.request` is never imported here
```

```python
# app/api.py
```

### `no-cycles`

Each import on a cycle is found. One under `if TYPE_CHECKING:` never runs and is left out, and `ignoring="deferred-imports"` leaves out those made inside a function, one that is called while the module loads among them.

A read of a name through an import counts as an import of what it reads, made where the read stands: `import app.stock.items` asks nothing of a package that is still running, and `app.stock.items` asks it for the name. What the import that gives the name has loaded adds nothing, nor does what any other has that always ran before the read: one above it, in the same block or in one around that. One under an `if` or in a `try` counts for what stands in there with it, and not for what comes after, but for the `else` of that `try`. A read inside a function is found whether or not anything calls the function, as an import there is, and the same option leaves out both. It is found also where the import beside it is not: in a function of `app/stock/orders.py`, `import app.stock.items` asks nothing of `app.stock`, and `app.stock.items` read there does. Python loads that, and finds the name by the time the function is called.

```python
# app/orders.py
from app import customers  # found
```

```python
# app/customers.py
import typing

if typing.TYPE_CHECKING:
    from app import orders
from app import orders  # found


def later():
    from app import orders
```

```python
# app/stock/__init__.py
from app.stock import prices  # found
```

```python
# app/stock/prices.py
import app.stock.items

ITEMS = app.stock.items.ALL  # found: `app` has no `stock` until `app/stock/__init__.py` has run


def later():
    return app.stock.items.ALL
```

```python
# app/stock/items.py
ALL = []
```

### `one-config`

Where a name may be read. To set or delete a part of it is to read it, as Python does. A function is found where it is taken, so handing it on is found once, and what is done with it is not.

```python
# app/api.py
import os
import posix
from os import environ, getenv as read

os.environ["HOME"]  # found
read("HOME")  # found
os.environ["HOME"] = "/"  # found
get = os.getenv  # found
get("HOME")  # found


def settings(load=os.getenv):  # found
    return load("HOME")  # not seen


getattr(os, "getenv")("HOME")  # not seen
posix.environ  # not seen: the same object by its second name
```

```python
# app/config.py
import os

HOME = os.environ["HOME"]
```

### `banned-calls`

What nobody may call, by the name of what is called and not of how the code writes it.

```python
# app/api.py
import datetime
from datetime import datetime as clock

datetime.datetime.utcnow()  # found
clock.utcnow()  # found
now = clock.utcnow
now()  # found
print("started")  # found

handler = {"now": clock.utcnow}
handler["now"]()  # not seen
(clock.utcnow if now else clock.now)()  # not seen


class Job:
    now = clock.utcnow

    def run(self):
        self.now()  # not seen


sorted([], key=print)  # not seen
```

Name what a module or a class gives: `datetime.datetime.utcnow`, `uuid.UUID`. A method that an object has, such as `requests.Session.get`, fails the rule, for eess-py does not follow which class an object is of. Name the object instead, where a module binds it: `.not_call("app.http.session.get")`. A class that is compiled, such as `sqlite3.Cursor`, does not say what its objects have: a rule that names a method of it passes, whatever the code does.

What a library hands on under a name of its own is not seen, whether it is installed or not: with `from datetime import datetime as Clock` in `somelib`, `somelib.Clock.utcnow()` passes ([the recorded verdict](https://github.com/NielsPeter/eess/blob/main/native/conformance/cases/py-rules/calls/rules.json), "imported from what is not there"). A name from a module of your own project that eess-py does not find is another matter: it fails the rule, and the finding says what to do, such as which folder to give in `script_dirs`.

Three cases of that may surprise you:

- Your project lies under `src/` and is not installed: every name from its own package. Install it, or give `script_dirs=["src"]`; either answers them all.
- A library is not installed, and a file of yours has its name (`app/parsers/pydantic.py`, and no `pydantic`): eess-py cannot tell which of the two is meant. Install the library. The folder that the finding offers too helps only where your own file is the one meant.
- `from .local_settings import *`, and that file is not there: every name the importing file does not bind itself may come from it, `len` and `int` among them. Generate the file before the rules run, or leave the importing file out with `.do_not_reside_in("app/settings.py")`.

What eess-py finds and cannot read is covered too. A module of yours that does not parse, or is not UTF-8, fails the rules itself; once `ignore` leaves it out, or the rule selects other files only, a name that comes from that module is not judged, whatever the name is and whether an import names it or a `*` import takes it: the finding says that the module is not read. Correct the file, or run the rules on the Python that it is written for. Under a `*` import of such a module, a name that the importing file binds itself is not judged either, as under a `*` import of a module that binds the name: which of the two it is turns on the order of the statements, which eess-py does not read.

A module of your own project that has no source is not: an extension module built in the project's tree (`app/_speedups.abi3.so`) is passed over as a library is. What it binds is not read, and a name taken from it passes.

### `no-silent-handler`

A broad `except` that raises nothing, calls nothing and does not use the exception it caught. Any call counts, for no name says which of them tells someone; so `log.error("failed")` passes, where eess-ts's `noSilentCatch()` asks for the exception in it.

```python
# app/api.py
import contextlib
import logging

FAILED = 0
errors = (ValueError, Exception)

try:
    ...
except Exception:  # found
    pass

try:
    ...
except:  # found
    FAILED += 1

try:
    ...
except errors:  # found: what `errors` holds is not known
    pass

try:
    ...
except Exception as error:
    logging.error("failed: %s", error)

try:
    ...
except Exception:
    dict()  # not seen


class Site:
    errors = Exception

    def run(self):
        try:
            ...
        except self.errors:  # not seen
            pass


with contextlib.suppress(Exception):  # not seen
    ...
```

What is taken of a value is passed over, whatever holds it: `except held.Error`, where `held` is what a call gives, is not seen either.

`contextlib.suppress` is a call, so ban it as one: `.not_call("contextlib.suppress")`. That bans `suppress(FileNotFoundError)` too.

### `no-broad-handler`

`.should().not_exist()` says that the filters select nothing, and names each thing they do select: here, no broad handler in the domain, silent or not. Every subject has it: `comments(p).that().reside_in("app/domain/**").and_().are_type_ignores().should().not_exist()` is "no `# type: ignore` in the domain". When there is none, the rule passes; so it does where the folder is not there at all, misspelt or gone (below). A glob that matches no file eess-py reads is also looked for in the folders the walk leaves out, a venv or `node_modules` among them, however it is written, and one of those that holds more than 500,000 entries is not read: the rule then fails and says so. A rule about what code does is cleared by a glob that matches files eess-py reads, narrowed by a filter that is no path, as `.are_type_ignores()` narrows `app/domain/**` here. A rule about a path that must stay gone (`reside_in("app/**/legacy.py")`) cannot be written beside such a folder yet: a second `reside_in` is looked for there too, and the rule fails until the folder is smaller.

```python
# app/domain/orders.py
def total(lines):
    try:
        return sum(line.price for line in lines)
    except Exception as error:  # found
        raise ValueError("no total") from error


def count(lines):
    try:
        return len(lines)
    except TypeError:
        return 0
```

```python
# app/api.py
try:
    ...
except Exception:  # not seen: the rule is about the domain
    raise
```

`.expect_empty()` says the same with no condition, and fails with a count the day something is selected. `not_exist()` names each one, so a finding can be waived on its line.

A rule like this cannot tell a folder that is gone from a folder whose name is misspelt: `reside_in("app/domian/**")` selects nothing and passes, and nothing is said of the `domian` in `reside_in("app/{domian,legacy}/**")`. Where the folder must exist, end the rule with `.expect_non_empty()`. eess-py fails the rule for what it can see is wrong: a glob that matches files the project's `ignore` or the walk leaves out, a folder's name without `/**`, a module's name (`app.domain`) where a path is read, `\` written for `/`, a path written from the working directory instead of the project's root, a leading `/`, and a filter that leaves out the very glob that selects (`reside_in(g).do_not_reside_in(g)`). Filters that leave nothing in another way, `do_not_reside_in("**")` among them, are not seen. The finding begins "This absence rule examined nothing because its selector … is broken", and `.expect_empty()` does not silence it.

A name that names nothing (`call("os.sytem")`) fails the rule as anywhere. So does a file that does not parse, or a handler whose exception types eess-py cannot read: either might be what the rule forbids. With another condition beside it (`.and_should().not_be_silent()`) it is an ordinary rule again: selecting nothing is then reported, not passed.

### `typed-functions`

Every parameter and the return. `have_type_hints(ignore_star_args=True, ignore_init_return=True)` lets `*args`, `**kwargs` and the return of an `__init__` go.

```python
# app/api.py
def half_done(name: str, age):  # found
    ...


def _private(name): ...


class Service:
    def run(self) -> None: ...

    def stop(self): ...  # found


double = lambda n: n * 2  # not seen
```

### `typed-fields`

The fields of classes. Without `.are_class_fields()` the rule asks a hint of every name at the top of a module too. The members of an enumeration are not asked. Whether a class of another package's is one (Django's `TextChoices`) is read of that package where it is installed; where it is not, the rule names the class: see below.

```python
# app/models.py
import dataclasses


@dataclasses.dataclass
class Order:
    id: int
    lines = []  # found

    def __init__(self):
        self.total = 0  # not seen


LIMIT = 10
```

Where the rules run without the package, each member of such an enumeration is found. Do not write the hint, which a type checker refuses there: install the package, or name its enumerations in the rule:

```python
.should().have_type_hints(enumerations=["django.db.models.TextChoices", "django.db.models.IntegerChoices"])
```

The members of each class under one of them are then not asked, in the files that are there and in each new one. `StrEnum` of `strenum` and of `backports.strenum`, which stands for `enum.StrEnum` on an older Python, is known without being named.

Nothing says what a package that is not installed holds, so the rule is taken at its word, and the run says so beside the verdict, with a count: `django.db.models.TextChoices` (12). A misspelt name has a count of 0.

- **A name that a call gives is still found** in such a class (`LENT = models.lent()`), for a call may give anything. Only `enum.auto()` and `enum.member()` are known to give a member.
- **The name itself is checked.** Where the package is installed, a class that does not extend `enum.Enum` fails the rule. So does a class of the project's own, since eess-py reads what that extends: name the package's class. A name of a package that no file imports, or one that an installed package does not have, fails the rule too.
- **A wrong name hides something only where its package is not installed.** Nothing there says that `django.views.generic.View` is no enumeration. A rule that names it passes over each name in a view that is bound to a plain value (`template_name = "order.html"`), and only the count shows it. Run the rule once where the package is installed when you change the list: a wrong name fails there.

One class alone is waived in its file:

```python
# app/choices.py
from django.db import models


class Status(models.TextChoices):
    OPEN = "open"  # found, where Django is not installed


# eess-exclude-start typed-fields: a type checker refuses a hint on a member
class Kind(models.TextChoices):
    BOOK = "book"
    FILM = "film"
# eess-exclude-end
```

A lone `# eess-exclude` covers the next line only, so above the `class` line it covers no member. Where the rules run with the package too, such a comment waives nothing there, which fails the rule: name the class in the rule instead.

pydantic's `model_config` wants `ClassVar[ConfigDict]`. attrs's `attr.ib(type=int)` takes no hint beside its `type`: write `x: int = attr.ib()`, or waive it.

### `ignores-say-why`

An ignore gives a reason when words are left once the codes are taken off. Whether the reason is good nobody can say: `# TODO` is one.

```python
# app/api.py
one: int = "found"  # type: ignore
two: int = "found"  # type: ignore[assignment]
three: int = "3"  # type: ignore[assignment]  # the stub is wrong until 2.0
four: int = "4"  # type: ignore  # TODO
import os  # noqa
# mypy: ignore-errors
```

`# noqa` and a comment that turns a checker off for a whole file are not read: only the ignores of mypy, pyright, ty and pyrefly on a line.

## What a module loads

`not_import` asks what a module imports itself. What those modules import in turn it does not follow, so a rule about one module passes over a way through another:

```python
# app/cli.py
from app import totals


def main() -> None:
    print(totals.of_today())
```

```python
# app/totals.py
import sqlite3


def of_today() -> int:
    return sqlite3.connect("shop.db").execute("select sum(price) from item").fetchone()[0]
```

```python
# app/usage.py
def main() -> None:
    from app import totals

    print(totals.__doc__)
```

```python
# load_rules.py
from eess_py import modules, modules_named, project

p = project()
RULES = [
    modules(p).that().reside_in("app/cli.py")  # passes: app/cli.py does not import sqlite3 itself
    .should().not_import(modules_named("sqlite3"))
    .rule(id="cli/no-database", because="the command line answers at once, and opens no database"),

    modules(p).that().reside_in("app/**")  # finds the import in app/totals.py
    .should().not_import(modules_named("sqlite3"))
    .rule(id="app/no-database", because="the shop keeps its items in files"),
]
```

**Select every module that may stand between**, as the second rule does. If no module under `app/` imports `sqlite3`, none of them loads it by way of another. A module that you leave out, because it is the one that may, is a way that the rule does not see.

**Where only one module or a few are meant, ask Python.** A test imports the module in a new interpreter, and looks at what that then holds:

```python
# test_loads.py
import subprocess
import sys

import pytest


def loaded_by(module: str) -> set[str]:
    """Every module that a new Python holds once it has imported `module`."""
    run = subprocess.run([sys.executable, "-c", f"import sys, {module}; print(*sys.modules)"], check=True, capture_output=True, text=True)
    return set(run.stdout.split())


@pytest.mark.parametrize("module", ["app.cli", "app.usage"])
def test_it_loads_no_database(module: str) -> None:
    assert "sqlite3" not in loaded_by(module)
```

It fails for `app.cli`. It passes for `app.usage`, whose import is made only when `main` runs. It sees what an installed package loads too, and an import by a computed name. It needs a module that can be imported where the tests run, and it does not say by which way the thing was loaded: `python -X importtime -c "import app.cli"` prints that.

**What a function reaches through the functions it calls, no rule of eess-py says.** "A click asks no model" is such a sentence, and a rule over the module's imports is the wrong one for it: the module may import what this function never calls. Hold it with a test that runs the function with the network shut.

## The other dialects, in Python

A Python project needs only its own toolchain. Rules about its Markdown, its feature files and its class diagrams are written in Python and judged by the same native engine, with no Node ([ADR-027](https://github.com/NielsPeter/eess/blob/main/adr/027-every-host-language-writes-every-dialect.md)). Each dialect is a package of its own:

| Rules about                    | Package              | Imported as          |
| ------------------------------ | -------------------- | -------------------- |
| Markdown                       | `eess-md`            | `eess_md`            |
| Gherkin's feature files        | `eess-gherkin`       | `eess_gherkin`       |
| Mermaid's class diagrams       | `eess-mermaid`       | `eess_mermaid`       |
| two of them against each other | `eess-crossvalidate` | `eess_crossvalidate` |

Nothing here binds to code. There is no Python package for rules about TypeScript code, and from Python `eess-crossvalidate` holds Markdown to feature files and a table to its ER diagram, and no more: it holds no diagram or story to code, TypeScript's or Python's ([What a Python host refuses](#what-a-python-host-refuses)). Rules about Python code are eess-py's, above.

Each package brings `eess`, whose command `eess check` judges the rules of every dialect, and with it `eess-binding`, the engine. `eess-crossvalidate` brings `eess-md` and `eess-gherkin` too. Each is on PyPI:

```sh
pip install eess-md eess-gherkin eess-mermaid eess-crossvalidate
```

That is for an environment that is your own. In a project that uv keeps from a lock, write `uv add --dev` for `pip install` (or `uv add --group test`, where CI installs that group): what `uv pip install` puts there, the next `uv sync` takes out again, as the [README's first section](https://github.com/NielsPeter/eess/blob/main/packages/py/README.md#1-install-it) says.

A build that is newer than the last release is installed from its wheels. Every build makes the wheels of all seven packages together, so the folder that the [README's first section](https://github.com/NielsPeter/eess/blob/main/packages/py/README.md#1-install-it) fetches, `vendor/eess`, holds these four beside `eess-py`. Follow it to the line that adds a dependency, and name the dialects you want there. You do not need `eess-py` for them:

```sh
uv add --dev eess-md eess-gherkin eess-mermaid eess-crossvalidate
```

From a checkout of the repository, with Rust, maturin and uv, this builds the wheels of your own platform into a folder, which `find-links` then names:

```sh
python native/crates/eess-seam-python/wheels.py --profile binding-quick --only platform --only py --out vendor/eess
```

With uv, put `uv run` before each command below: `uv run eess check docs_rules.py`.

A rule is written as in TypeScript, in Python's spelling: `haveTitle()` is `have_title()`, and an object of options is keyword arguments, `have_section("Enforcement", depth=2)`. Two conditions are joined by `and_should()`: a second one straight after the first, which TypeScript takes, is not there in Python. So the guides to [Markdown](/markdown), [Mermaid](/mermaid) and [cross-validation](/crossvalidate) say what each step judges. eess-gherkin has no guide yet: each of its steps says what it takes in its docstring, `help(eess_gherkin.ScenariosFilters)`.

A rule file holds its rules in `RULES`, as eess-py's does. It may be kept anywhere, `tools/eess/` as well as the root; here each is in the root, to keep the commands short. Its paths and globs are read from the folder the command is run in, so run from the project's root. What a rule raises (`ArchRuleError`, `Refused`, `CannotJudge`) is imported from the dialect you installed, as from `eess`.

### A project to try them on

Two pages, a feature file and a class diagram. Each has something wrong with it, which a rule below finds and the page then mends. The first line of each file is a comment that says where it is kept. It is part of the file, so the line numbers in the reports count it.

```markdown
<!-- docs/guide.md -->

# Guide

Start with the [install notes](install.md), then read [how a payment is retried](retries.md).
```

```markdown
<!-- docs/install.md -->

Install it with `pip`.
```

```gherkin
# specs/orders.feature
Feature: Orders

  Scenario: Place an order
    Given a basket
    When it is paid
    Then an order is placed

  Scenario: Place an order
    Given a basket and a voucher
    When it is paid
    Then an order is placed at the lower price
```

```mermaid
%% docs/shop.mmd
classDiagram
  class BaseRepository {
    <<abstract>>
    +save()
  }
  class OrderRepository {
    <<repository>>
  }
  class CustomerRepository {
    <<repository>>
  }
  BaseRepository <|-- OrderRepository
```

### Markdown: `eess_md`

```python
# docs_rules.py
from eess_md import corpus, docs, links

c = corpus(roots=["docs/**/*.md"])

RULES = [
    links(c).that().are_internal().should().resolve()
    .rule(id="docs/links", because="a reader follows them", suggestion="correct the path, or write the page it names"),

    docs(c).should().have_title()
    .rule(id="docs/titles", because="the site's menu lists a page by its title", suggestion="begin the page with a `# ` heading",
          docs="https://example.org/handbook#pages"),
]
```

```sh
eess check docs_rules.py
```

```
Architecture Violation [1 of 2]

  Rule: docs/links — that are internal should resolve to an existing file

  broken link: "retries.md" does not resolve to a file in the repo
  docs/guide.md:5 — docs/guide.md → retries.md

    2 |
    3 | # Guide
    4 |
  > 5 | Start with the [install notes](install.md), then read [how a payment is retried](retries.md).
    6 |
  Why: a reader follows them
  Fix: correct the path, or write the page it names

Architecture Violation [2 of 2]

  Rule: docs/titles — should have a title

  no title: the document has no heading
  docs/install.md:1 — docs/install.md

  > 1 | <!-- docs/install.md -->
    2 |
    3 | Install it with `pip`.
    4 |
  Why: the site's menu lists a page by its title
  Fix: begin the page with a `# ` heading
  Docs: https://example.org/handbook#pages

✗ eess — 2 rules across 1 file · 2 of 2 rules failing · 2 violations (67ms)
```

A finding says the rule, what is wrong, and the file and the line. `Why:` is the rule's `because`, `Fix:` its `suggestion`, and `Docs:` its `docs`: where the rule is written down, a link or a path. The command exits 1. In the summary a file is a rule file: two rules of one rule file, over two pages.

Mend both pages:

```markdown
<!-- docs/guide.md -->

# Guide

Start with the [install notes](install.md).
```

```markdown
<!-- docs/install.md -->

# Install

Install it with `pip`.
```

```sh
eess check docs_rules.py
```

```
✓ eess — 2 rules across 1 file · 0 failing (74ms)
```

That line is all a run prints when every rule holds, and the command exits 0.

### Gherkin: `eess_gherkin`

```python
# spec_rules.py
from eess_gherkin import features, scenarios

specs = features(roots=["specs/**/*.feature"])

RULES = [
    scenarios(specs).should().have_unique_titles()
    .rule(id="specs/unique-titles", because="a test cites a scenario by its title", suggestion="give each scenario a title of its own"),
]
```

```sh
eess check spec_rules.py
```

```
Architecture Violation [1 of 2]

  Rule: specs/unique-titles — should be unique by title

  specs/orders.feature › Place an order has the same title as 1 other: specs/orders.feature:9; titles must be unique within a feature file, or a citation of one is ambiguous
  specs/orders.feature:4 — specs/orders.feature:4 › Place an order
  Why: a test cites a scenario by its title
  Fix: give each scenario a title of its own

…
✗ eess — 1 rule across 1 file · 1 of 1 rule failing · 2 violations (16ms)
```

Each of the two scenarios is a finding, so the second, cut here, names line 9. `have_tag()` and `reside_in_feature_file()` select scenarios, and `satisfy()` takes a predicate or a condition of your own.

Give the second scenario a title of its own:

```gherkin
# specs/orders.feature
Feature: Orders

  Scenario: Place an order
    Given a basket
    When it is paid
    Then an order is placed

  Scenario: Place an order with a voucher
    Given a basket and a voucher
    When it is paid
    Then an order is placed at the lower price
```

```sh
eess check spec_rules.py
```

```
✓ eess — 1 rule across 1 file · 0 failing (11ms)
```

### Mermaid: `eess_mermaid`

```python
# diagram_rules.py
from eess_mermaid import classes, diagram

shop = diagram("docs/shop.mmd")

RULES = [
    classes(shop).that().have_stereotype("repository").should().extend("BaseRepository")
    .rule(id="diagram/repositories", because="what every repository does is drawn once",
          suggestion="draw `BaseRepository <|--` to the class"),
]
```

```sh
eess check diagram_rules.py
```

```
Architecture Violation [1 of 1]

  Rule: diagram/repositories — that have stereotype <<repository>> should extend BaseRepository

  CustomerRepository does not extend BaseRepository
  docs/shop.mmd:10 — CustomerRepository

     7 |   class OrderRepository {
     8 |     <<repository>>
     9 |   }
  > 10 |   class CustomerRepository {
    11 |     <<repository>>
    12 |   }
    13 |   BaseRepository <|-- OrderRepository
  Why: what every repository does is drawn once
  Fix: draw `BaseRepository <|--` to the class

✗ eess — 1 rule across 1 file · 1 of 1 rule failing · 1 violation (11ms)
```

`diagram()` takes the path of a file or the text of a diagram. It is read by eess's own grammar of class diagrams, which the engine has: Mermaid's own parser is not asked ([What a Python host refuses](#what-a-python-host-refuses)).

Draw the line the `Fix:` names:

```mermaid
%% docs/shop.mmd
classDiagram
  class BaseRepository {
    <<abstract>>
    +save()
  }
  class OrderRepository {
    <<repository>>
  }
  class CustomerRepository {
    <<repository>>
  }
  BaseRepository <|-- OrderRepository
  BaseRepository <|-- CustomerRepository
```

```sh
eess check diagram_rules.py
```

```
✓ eess — 1 rule across 1 file · 0 failing (12ms)
```

### Two dialects against each other: `eess_crossvalidate`

`eess_crossvalidate` judges two dialects against each other. Two of its functions judge where they are called: `scenario_citations_resolve(corpus(…), features(…))` and `table_er_agree(corpus(…), table=…, entity=…)`. They make no rule to hold in `RULES`, and `eess check` reads the `RULES` of a file. So the call goes in the rule file whose rules it belongs with, above them. Here that is `spec_rules.py`, and one more page cites a scenario:

```markdown
<!-- docs/checkout.md -->

# Checkout

An order is placed as `specs/orders.feature` "Pay for a basket" says.
```

```python
# spec_rules.py
from eess_crossvalidate import scenario_citations_resolve
from eess_gherkin import features, scenarios
from eess_md import corpus

specs = features(roots=["specs/**/*.feature"])

scenario_citations_resolve(corpus(roots=["docs/**/*.md"]), specs)

RULES = [
    scenarios(specs).should().have_unique_titles()
    .rule(id="specs/unique-titles", because="a test cites a scenario by its title", suggestion="give each scenario a title of its own"),
]
```

```sh
eess check spec_rules.py
```

```
Architecture Violation [1 of 2]

  Rule: crossval/scenario-citations-resolve — markdown scenario citations should resolve against the feature set

  cites 'Pay for a basket' in `specs/orders.feature` — no such scenario in that feature file
  docs/checkout.md:5 — docs/checkout.md:5
  Why: a renamed or deleted scenario must not silently orphan the story that cites it

Architecture Violation [2 of 2]

  Rule: eess: rule file

  This rule file stopped at what is found above: nothing after that call ran, and no rule in its RULES was judged, so what they find is not in this report.
  spec_rules.py:8 — spec_rules.py
  Fix: Clear what is found above, then run again to see the rest of this file. To have its rules judged whatever else is found: hold each in `RULES = [rule1, rule2]` and leave out its `.check()`, for `eess check` judges what RULES holds. A preset is judged where it is called, so call it in a test of its own, or in another rule file.

✗ eess — 0 rules across 1 file · 1 of 0 rules failing · 2 violations (90ms)
```

The call raises what it finds, so the file stops there. Its own rules are not judged in that run: one citation that does not resolve hides what `specs/unique-titles` would find, until the citation is mended. What the second finding's `Fix:` says of "another rule file" holds only for one that has rules of its own (below).

The summary counts rules, and a finding of the rule file itself is counted as failing and is no rule. That is how "1 of 0 rules failing" comes about, and with more rule files the first number can pass the second ([bug 0200](https://github.com/NielsPeter/eess/blob/main/work/bugs/0200-a-failing-rule-file-reports-one-of-zero-rules.md), [bug 0781](https://github.com/NielsPeter/eess/blob/main/work/bugs/0781-a-run-whose-rule-file-did-not-load-says-1-of-0-rules-failing.md)).

Cite the scenario by the title it has:

```markdown
<!-- docs/checkout.md -->

# Checkout

An order is placed as `specs/orders.feature` "Place an order" says.
```

```sh
eess check spec_rules.py
```

```
✓ eess — 1 rule across 1 file · 0 failing (85ms)
```

The summary counts the file's one rule and says nothing of the call, though the call judged. A call that examines nothing does not pass in silence: it fails, as a rule does. A file that holds the call and no `RULES` is refused, whatever the call found: `eess check` says it "defines no RULES" ([bug 1050](https://github.com/NielsPeter/eess/blob/main/work/bugs/1050-eess-check-refuses-a-rule-file-that-holds-only-a-call-that-judged.md)). Where a call is all there is, run it in a test, or as a script:

````markdown
<!-- docs/order.md -->

# Order

## Properties

| Name  | Type   |
| ----- | ------ |
| total | string |

```mermaid
erDiagram
  ORDER {
    decimal total
  }
```
````

```python
# check_order.py
from eess_crossvalidate import MdDocument, table_er_agree
from eess_md import corpus, pattern


def entity(document: MdDocument) -> str | None:
    return "ORDER" if document.rel_path == "docs/order.md" else None


table_er_agree(
    corpus(roots=["docs/**/*.md"]),
    table={"section": pattern("^Properties$"), "name": pattern("^Name$"), "type": pattern("^Type$")},
    entity=entity,
)
```

```sh
python check_order.py
```

```
…
eess.ArchRuleError: Architecture Violation [1 of 1]

  Rule: crossval/table-er-agree — entity property tables and their erDiagram should agree

  type of 'total' disagrees: table says 'string', erDiagram says 'decimal'
  docs/order.md:11 — docs/order.md
  Why: the two representations must state the same type
```

Write the type the diagram has:

````markdown
<!-- docs/order.md -->

# Order

## Properties

| Name  | Type    |
| ----- | ------- |
| total | decimal |

```mermaid
erDiagram
  ORDER {
    decimal total
  }
```
````

```sh
python check_order.py
```

A script of a call prints nothing where the call finds nothing, and exits 0.

A function of yours that one takes is asked as it judges: `entity=` of each document, an `MdDocument`, whole, answering the entity's name or `None`; `extract=` of each line of prose, answering a list of `{"path": …, "title": …}`. Whatever such a function raises, `CannotJudge` too, and an answer of another kind refuse the call by name (`author-function-raised`, `cannot-judge-not-taken`, `author-function-answered-no-data`): no document or line is passed over for it. A citation has its `path` and, where it names a scenario, its `title`, and no other key; TypeScript takes one with more.

`report="return"` hands the findings back and raises nothing, and `report="warn"` warns of them. What is handed back is yours to act on: `eess check` does not see it.

`correspondence()` is a rule, and goes in `RULES` like any other: two selections held to each other, each element named by a function of yours. A selection is a dict of its `elements`, its `label` and `identify`; a list of your own is one, and `files()` makes one of the files a glob names, whose texts it does not read. Here a list of the pages a reader is sent to is held to the pages there are:

```python
# index_rules.py
from eess_crossvalidate import correspondence, files

LISTED = ["docs/order.md", "docs/refund.md"]

listed = {"elements": LISTED, "label": "listed page", "identify": lambda path: {"name": path, "file": "index_rules.py", "line": 4}}
pages = files(glob="docs/*.md", label="page", identify=lambda file: {"name": file.path, "file": file.path, "line": 1})
RULES = [
    correspondence(left=listed, right=pages)
    .should()
    .be_complete(direction="left-to-right")
    .rule(id="docs/listed-pages-are-there", because="a page the list names is one a reader opens"),
]
```

```sh
eess check index_rules.py
```

```
Architecture Violation [1 of 1]

  Rule: docs/listed-pages-are-there — correspondence

  listed page "docs/refund.md" has no matching page
  index_rules.py:4 — docs/refund.md
  Why: a page the list names is one a reader opens

✗ eess — 1 rule across 1 file · 1 of 1 rule failing · 1 violation (17ms)
```

Two elements correspond where `identify` names them alike, or by `key_by=` or `match_by=` where you give one (a `match_by` answers `True` or `False` and nothing else here; TypeScript reads its `matchBy` by its truth, and refuses one that answers nothing); `be_complete()` asks that none lacks its counterpart, and `preserve_relations(left=…, right=…)` that what an element is related to, its counterpart is too. A correspondence with no check is no rule, and has no `check()`. Its functions are held as the two above are: whatever one raises, `CannotJudge` too, and an answer of another kind refuse the rule by name, and no element is passed over for it. What `identify` answers is what a finding says of an element: eess holds nothing to compare it with, so a file or a line it names wrongly is shown as it was named. The files are selected as `files()` is called, which is as the rule file is read. A side may also be what a rule of eess-md, eess-gherkin or eess-mermaid selects: `links(c).that().are_internal().select(label="linked record", identify=…)` hands back the elements the filters admit, each the record a function of yours is handed elsewhere, read as `select()` is called. It judges nothing, and a filter that cannot judge an element refuses it by name: a side is never short in silence.

### Several files, pytest, and `.check()`

`eess check` takes several rule files, of any dialects, and ends them as one run with one summary:

```sh
eess check docs_rules.py spec_rules.py diagram_rules.py
```

```
✓ eess — 4 rules across 3 files · 0 failing (94ms)
```

In pytest, `rules_test()` makes one test of each rule, named by its id. Every dialect has it:

```python
# test_docs_rules.py
from docs_rules import RULES

from eess_md import rules_test

test_docs = rules_test(RULES)
```

```sh
python -m pytest -v test_docs_rules.py
```

```
…
test_docs_rules.py::test_docs[docs/links] PASSED                         [ 50%]
test_docs_rules.py::test_docs[docs/titles] PASSED                        [100%]

============================== 2 passed in 0.11s ===============================
```

A test that fails prints the report that `eess check` prints of its rule. One thing `eess check` says and these tests do not:
a [waiver comment](./violation-reporting.md) that waives nothing, in a file its rule does not examine. A project that uses pytest only is not told of it, so
run `eess check` in CI too.

A rule judges itself where `.check()` is called on it:

```python
# check_titles.py
from eess_md import corpus, docs

docs(corpus(roots=["docs/**/*.md"])).should().have_title().check()
```

```sh
python check_titles.py
```

It prints nothing where the rule holds. Where it does not, `.check()` raises `ArchRuleError`, an `AssertionError`, with the same report, as `table_er_agree()` did above; a rule that was given no id is named there by what it says. `.warn()` says the same as an `ArchWarning` and goes on, and `.violations()` hands the findings back.

### A rule over what already breaks it

A rule that a project already breaks is turned on with a baseline: what the rule finds today is written to a file once, and from then on a run passes on those findings and fails on a new one. Two commands do it, for the rules of every dialect, eess-py's among them:

```markdown
<!-- docs/legacy.md -->

# Legacy

See [the old notes](old-notes.md) and [the plan](plan.md).
```

```python
# legacy_rules.py
from eess_md import corpus, links

RULES = [
    links(corpus(roots=["docs/**/*.md"])).should().resolve()
    .rule(id="docs/links", because="a reader follows them"),
]
```

```sh
eess baseline legacy_rules.py --output docs-baseline.json
```

```
Baseline created: 2 entries accepted (no previous baseline).
Written to: docs-baseline.json
```

Commit the file. `--output` may be left out: the file is then `arch-baseline.json`. In the build, the run names it:

```sh
eess check legacy_rules.py --baseline docs-baseline.json
```

```
✓ eess — 1 rule across 1 file · 0 failing · 2 held back by the baseline (58ms)
```

The summary says how many findings the baseline held back, so a green that rests on one names the number it rests on. A third broken link is new:

```markdown
<!-- docs/legacy.md -->

# Legacy

See [the old notes](old-notes.md) and [the plan](plan.md).

And [the minutes](minutes.md).
```

```sh
eess check legacy_rules.py --baseline docs-baseline.json
```

```
Architecture Violation [1 of 1]

  Rule: docs/links — should resolve to an existing file

  broken link: "minutes.md" does not resolve to a file in the repo
  docs/legacy.md:7 — docs/legacy.md → minutes.md
…
✗ eess — 1 rule across 1 file · 1 of 1 rule failing · 1 violation · 2 held back by the baseline (58ms)
```

What a baseline is, and is not:

- **A finding is known by its rule, its file and what it says**, as many times as the baseline holds it, and not by its line: code that moves within a file stays known. Many findings say the same (every bare `# type: ignore` of eess-py's `have_a_reason()` does), so one more of them in a file is new: the run then shows that file's findings of the text, and says how the count grew, for it cannot tell which of them is the new one. One mended and another added, of the same text in the same file, is the count the baseline holds, and passes.
- **The file's paths are written from the baseline's root**, whichever folder the command is run in and whichever folder the rule file names: the root of the git repository the baseline lies in, or, where no repository holds it, the nearest folder at or above the baseline that holds the project's `pyproject.toml`, `setup.py` or `setup.cfg`. `root` in the file is the way from the baseline to that root. So the build may run the command from another folder of the repository than you did, where the rule file's `project()` names the same folder from there, and the baseline goes with the project to another folder or another machine. It never holds a path as your machine has it: where its root does not hold a file the rules found, the baseline is refused by the name `baseline-root-holds-not-every-file`, with the root it took, and nothing is written. Write it into the folder that holds the files, or one above it.
- **A file that is moved or renamed** has new findings where it is now, and the run fails on them. Write the baseline again; it says what it took in and what it dropped (`Baseline updated: 4 → 4 entries (+3, −3)`, for a file of three findings that was renamed). When nothing of a baseline matches, the run says so and names the likely causes.
- **A finding that was mended** stays in the file until the baseline is written again, and no run says so: read the `−` of the next `eess baseline`, and write it again as the count falls, or the mended finding may come back unseen.
- **Read the `+` before you commit a baseline written again.** The pair after the arrow counts entries, as the numbers around the arrow do: `(+0, −2)` is two findings mended and none taken in, and a `+` that is not 0 is that many findings the file now accepts that it did not before, which the line says in words too. One more finding of a text a file already held is a `+1`. The count is by rule, file and text, as the baseline knows a finding: a finding added where another of the same text in the same file was mended is no `+` and no `−`, so `(+0, −2)` is also what three mended and one added of one text in one file print. That is the same limit as above: a run passes on it too.
- **What cannot be judged is in no baseline.** A finding that says something is not known, a rule that examined nothing, a rule file that did not load: `eess baseline` leaves each out, lists it, and exits 1, and `eess check --baseline` fails on it as it does without one. Where the file would lose entries in such a run, or no rule was judged at all, it is left as it was: they may be missing for that alone.
- **A rule whose words change** (a filter added, a step taken out) is another rule to the baseline: the run says which, and that its findings are reported as new.
- **A comment that waives a finding** still waives it: the baseline is asked about what the waivers left. A comment that waives nothing is in no baseline: `eess baseline` lists it with its line and exits 1, for it would excuse the next finding written under it. Take the comment out with the fix.
- **The file is `eess`'s own.** eess-ts writes a baseline too, which knows a finding by its rule and its text alone; each command says so of the other's file and reads none of it.
- **The count is on the summary line**, which the terminal's report has: `--format json` and GitHub's annotations show the findings left and no count.
- **`.check()` takes no baseline yet**, so neither does a rule under pytest: keep a rule that is being adopted in a rule file of its own, run by `eess check --baseline`, until it holds. `diffAware()` is not offered.

To leave out a few findings by name instead, a rule takes `.excluding()`: an element as a finding names it, after the `—` on the line of its file (`.excluding("docs/legacy.md → old-notes.md")`), or a `pattern()`. It cannot hide a rule: an exclusion that matches nothing fails the rule, and so does a list that takes every finding of its rule, unless the rule says `.expect_all_excluded()`. In Markdown and in Python a comment on the line above a finding leaves that one out, and the run lists what comments left out: `<!-- eess-exclude docs/links: the page comes with the next release -->`, and in a `.py` file `# eess-exclude app/plain-queries: the price list is replaced in March` ([Waiving a finding](https://github.com/NielsPeter/eess/blob/main/packages/py/README.md#waiving-a-finding)). A feature file and a diagram have no such comment. A rule that is not to fail anything yet is run by `.warn()`, in a test.

### What a call is given

eess-py's `.call("subprocess.run")` says which function a call is of, and follows the file's imports. What the call gives it is for a function of your own to judge, which is handed the call's arguments as the file writes them:

```python
# app/jobs.py
import subprocess
from subprocess import run

from app.db import store


def archive(folder, **options):
    subprocess.run(["tar", "-cf", "old.tar", folder], check=True)
    run(["rm", "-r", folder])
    subprocess.run(["sync"], **options)


def prices():
    return store.fetch("clerk", "select price from item")


def clerks():
    return store.fetch(query="clerk", role="owner")
```

```python
# app/db.py
class Store:
    def fetch(self, role, query): ...


store = Store()


def drop_prices():
    return store.fetch("owner", "delete from item")
```

```python
# call_rules.py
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


RULES = [
    calls(project()).that().call("subprocess.run")
    .should().satisfy(define_condition("say `check=`", each(says_check, "does not say `check=`")))
    .rule(id="process/says-check", because="a command that failed goes unseen"),

    calls(project()).that().call("app.db.store.fetch")
    .should().satisfy(define_condition("be read as the role `clerk`", each(is_read_as_the_clerk, "is not read as the role `clerk`")))
    .rule(id="store/clerk", because="another role may write"),
]
```

```sh
eess check call_rules.py
```

```
Architecture Violation [1 of 4]

  Rule: process/says-check — calls that call 'subprocess.run' should say `check=`

  does not say `check=`
  app/jobs.py:10 — run
…
  its keywords come from a `**`: write `check=` beside it
  app/jobs.py:11 — subprocess.run
…
  is not read as the role `clerk`
  app/db.py:10 — store.fetch
…
  is not read as the role `clerk`
  app/jobs.py:19 — store.fetch
…
✗ eess — 2 rules across 1 file · 2 of 2 rules failing · 4 violations (154ms)
```

- **`arguments` holds what the call writes, in its order.** Each has a `name` (its keyword; `None` for one given by its place, and for `*rest` and `**more`), a `kind` (`positional`, `keyword`, `var-positional` for `*rest`, `var-keyword` for `**more`) and a `value`, the text of the expression. A decorator that is a name alone (`@functools.cache`) is a call that writes none.
- **An argument may be given by its place in one call and by its name in another.** Ask for both, as `is_read_as_the_clerk` does. The last call of `app/jobs.py` holds `"clerk"` first, and gives it as the `query`.
- **A text is not what it means.** `store.fetch(ROLE, …)` is a finding of `store/clerk`, whatever `ROLE` holds, and so is `'clerk'` in single quotes. Python's own `ast.literal_eval(f"({argument.value})")` reads a string in any quotes, and one written in several parts. For what is none it raises a `ValueError`, and a function that raises stops its whole rule: no call is judged. So catch it, and raise `CannotJudge`.
- **What is not written, nobody can judge.** What `**options` holds, no file says, so the third call of `subprocess.run` is neither right nor wrong. A function that cannot judge raises `CannotJudge("why")`: the rule fails there with those words, and nothing waives it. Without that branch the finding would say that the call does not say `check=`, which nobody knows.
- **A `Call` does not say what it calls.** `run` and `subprocess.run` are one function here, which the text before the bracket does not show: leave that to `.call()`. What `.call()` passes over in silence ([`banned-calls`](#banned-calls)), your function is not asked about.

As a filter, a function of yours keeps the calls it answers `True` for, and the rule says nothing of the others. Under `.not_exist()` an answer of `False` is therefore a pass, and a `**` that the function does not ask about is a pass that nobody sees:

```python
# shell_rules.py
from eess_py import Call, CannotJudge, calls, define_predicate, project


def asks_for_a_shell(call: Call) -> bool:
    for argument in call.arguments:
        if argument.name == "shell":
            if argument.value in ("True", "False"):
                return argument.value == "True"
            raise CannotJudge("what its `shell=` holds is not written there: write `True` or `False`")
    if any(argument.kind == "var-keyword" for argument in call.arguments):
        raise CannotJudge("its keywords come from a `**`: write `shell=` beside it")
    return False


RULES = [
    calls(project()).that().call("subprocess.run").and_().satisfy(define_predicate("ask for a shell", asks_for_a_shell))
    .should().not_exist()
    .rule(id="process/no-shell", because="a shell runs what a file name says"),
]
```

```sh
eess check shell_rules.py
```

```
Architecture Violation [1 of 1]

  Rule: process/no-shell — calls that call 'subprocess.run' and ask for a shell should not exist

  its keywords come from a `**`: write `shell=` beside it
  app/jobs.py:11 — subprocess.run
…
✗ eess — 1 rule across 1 file · 1 of 1 rule failing · 1 violation (50ms)
```

### A call that a function of one kind may not make

"No `async` function reads the store": a call that waits stops every other task of the event loop with it. For the calls that Python and its known libraries make so, take ruff and not a rule of your own: its [`ASYNC` rules](https://docs.astral.sh/ruff/rules/#flake8-async-async) know `time.sleep`, `requests`, `subprocess` and `open`, under another name too. What ruff cannot know is a function of your own project that waits, such as `store.fetch` here:

```python
# app/pages.py
import asyncio

from app.db import store
from app.db import store as items


async def direct():
    return store.fetch("clerk", "select 1")  # found


async def by_another_name():
    return items.fetch("clerk", "select 1")  # found


async def in_a_list():
    return [store.fetch("clerk", each) for each in ("select 1", "select 2")]  # found


def not_async():
    return store.fetch("clerk", "select 1")


async def in_a_thread():
    def work():
        return store.fetch("clerk", "select 1")

    return await asyncio.to_thread(work)


async def in_a_thread_by_a_lambda():
    return await asyncio.to_thread(lambda: store.fetch("clerk", "select 1"))


async def by_a_default(rows=store.fetch("clerk", "select 1")):
    return rows


async def called_in_place():
    def work():
        return store.fetch("clerk", "select 1")  # not seen

    return work()


async def through_another():
    return not_async()  # not seen
```

eess-py says which function each call is of, and Python's own `ast` says which function the call stands in:

```python
# async_rules.py
import ast
from functools import cache
from pathlib import Path

from eess_py import Call, calls, define_condition, each, project


@cache
def functions_of(file: str) -> list[ast.FunctionDef | ast.AsyncFunctionDef | ast.Lambda]:
    tree = ast.parse(Path(file).read_bytes())
    return [node for node in ast.walk(tree) if isinstance(node, ast.FunctionDef | ast.AsyncFunctionDef | ast.Lambda)]


def is_in_no_async_function(call: Call) -> bool:
    innermost = None
    for function in functions_of(call.file):  # an outer one before those in it
        body = function.body if isinstance(function.body, list) else [function.body]
        if body[0].lineno <= call.line <= (body[-1].end_lineno or 0):
            innermost = function
    return not isinstance(innermost, ast.AsyncFunctionDef)


RULES = [
    calls(project()).that().call("app.db.store.fetch")
    .should().satisfy(define_condition("be made by no async function", each(is_in_no_async_function, "is made by an async function")))
    .rule(id="store/not-in-async", because="the store waits for the database, and every task of the loop with it"),
]
```

```sh
eess check async_rules.py
```

```
Architecture Violation [1 of 3]

  Rule: store/not-in-async — calls that call 'app.db.store.fetch' should be made by no async function

  is made by an async function
  app/pages.py:9 — store.fetch
…
  is made by an async function
  app/pages.py:13 — items.fetch
…
  is made by an async function
  app/pages.py:17 — store.fetch
…
```

- **A call belongs to the innermost function whose body it stands in.** So a function that is handed to a thread is right, and one that is called where it stands is not seen, as ruff does not see it either. A parameter's default is made when the module is read, and by no `async` function.
- **What a function does through another one is not seen**, by this rule or by ruff: `through_another` waits for the store as `direct` does.
- **It goes by lines.** Two functions on one line are not told apart.
- **Ask for another kind in the last line:** the function's `name`, its `decorator_list`, or whether `innermost` is `None`, for a call that no function makes.
- **A call whose name eess-py cannot settle is a finding**, as in every rule. eess-py asks that first, and your function is not asked about such a call.

**Do not write a duty this way.** "Every page calls `authorize`" looks like the same rule turned round: take the findings of a rule over `calls`, and ask of each page whether one of them stands in it. But a call that eess-py cannot settle is among these findings too, so a page whose only call may be another `authorize` counts as one that has it, and the rule passes. eess-py has no word for such a duty yet. A duty to have a decorator can be written: it is the next section.

### Ask that a function has a decorator

"Every route asks for a login." First look at how your project asks. **A login that a parameter or the router asks for is no decorator**: FastAPI's `Depends(…)` and `dependencies=[…]`, a blueprint's `before_request`. A rule on decorators is red there over right code. Test it through the framework's own route table instead: one test that goes over `app.routes` (in Flask over `app.url_map`) and calls each without a login.

Where the login is a decorator, `have_decorator` keeps the functions that have it, and eess-py has no word yet for "must have it". A function of your own asks. In this shop `web/fakes.py` holds another `login_required`, for the tests, which hands the view back as it is:

```python
# web/orders.py
from flask import Blueprint
from flask_login import login_required
from flask_login import login_required as signed_in

from web import fakes

orders = Blueprint("orders", __name__)
returns = Blueprint("returns", __name__)


@orders.route("/orders")
@login_required
def every_order(): ...


@orders.route("/orders/<int:order>")  # found
def one_order(order): ...


@returns.route("/returns")  # found
def every_return(): ...


# eess-exclude web/login: here one logs in
@orders.route("/login")
def login(): ...


@orders.route("/late")  # found, though it asks for a login
@signed_in
def late(): ...


@orders.route("/drafts")  # not seen
@fakes.login_required
def drafts(): ...


@login_required  # found: the route below it is made without a login
@orders.route("/totals")
def totals(): ...


def as_text(order): ...
```

```python
# decorator_rules.py
import ast
from functools import cache
from pathlib import Path

from eess_py import Function, define_condition, define_predicate, each, functions, project


@cache
def tree(file: str) -> ast.Module:
    return ast.parse(Path(file).read_bytes())


def decorators(function: Function) -> list[str]:
    """The last name of each decorator as the file writes it, from the top: `route` of `@orders.route("/orders")`."""
    for node in ast.walk(tree(function.file)):
        if isinstance(node, ast.FunctionDef | ast.AsyncFunctionDef) and node.name == function.name:
            written = [one.func if isinstance(one, ast.Call) else one for one in node.decorator_list]
            if written and written[0].lineno == function.line:
                return [ast.unparse(one).split(".")[-1] for one in written]
    return []


def is_a_route(function: Function) -> bool:
    return "route" in decorators(function)


def asks_for_a_login(function: Function) -> bool:
    # The route takes what stands under it. So, from the `def` up, the login comes before a route.
    nearest = next(name for name in reversed(decorators(function)) if name in ("login_required", "route"))
    return nearest == "login_required"


RULES = [
    functions(project()).that().satisfy(define_predicate("are routes", is_a_route))
    .should().satisfy(define_condition("ask for a login", each(asks_for_a_login, "has no `@login_required` under its route")))
    .rule(id="web/login", because="an order is shown to the one who made it"),
]
```

```sh
eess check decorator_rules.py
```

```
Architecture Violation [1 of 4]

  Rule: web/login — functions that are routes should ask for a login

  has no `@login_required` under its route
  web/orders.py:17 — one_order
…
  has no `@login_required` under its route
  web/orders.py:21 — every_return
…
  has no `@login_required` under its route
  web/orders.py:30 — late
…
  has no `@login_required` under its route
  web/orders.py:40 — totals
…
```

It goes by the last name of each decorator, as the file writes it:

| the route has                                                             | the rule   |                           |
| ------------------------------------------------------------------------- | ---------- | ------------------------- |
| `@login_required` or `@flask_login.login_required`, called or not         | passes     | right                     |
| no login                                                                  | finds      | right                     |
| the login above it (`totals`): Flask registers the function without one   | finds      | right                     |
| the login under another name (`late`), or one with no name (`@guards[0]`) | finds      | wrong, and you see it     |
| **another module's `login_required`** (`drafts`)                          | **passes** | **wrong, and you do not** |

- **The one that passes is this function's, and yours to close.** Where another decorator of that name exists, forbid it by a second rule: `have_decorator("web.fakes.login_required")` with `should().not_exist()` finds `drafts`. There eess-py reads the name, through imports, `as` and assignments.
- **Choose the routes in your function too.** `have_decorator("web.orders.orders.route")` keeps the routes of that one blueprint. `returns` is another object, with a name of its own, and its routes would pass in silence until somebody adds the name. `is_a_route` takes any `.route`. What it does not take is a route made without the decorator, by `add_url_rule` or under another name.
- **Count them once.** The summary says how many the rule looked at ("`web/login` looked at 7 of the 13 functions"). Compare it with the framework's own list, `flask routes`.
- **A route that is open on purpose** says so on its line, as `login` does, and the run lists it.

### Classes

Several rules speak of a class, each of another thing that is done with it:

| What must hold                                               | Rule                                                                     | What it passes over                                 |
| ------------------------------------------------------------ | ------------------------------------------------------------------------ | --------------------------------------------------- |
| Nobody else makes an `Engine`                                | `calls(p)`, `.should().not_call("app.db.Engine")`                        | `Fast()`, a class under it: name it too             |
| Nobody else uses it: no call, no base, no hint               | `references(p)`, `.should().not_read("app.db.Engine")`                   | an import alone, and a hint written as a text       |
| Nobody else writes [a class under it](#what-a-class-extends) | `classes(p)`, `.that().extend("app.db.Engine")`, `.should().not_exist()` | the class itself                                    |
| [Each class here is one](#what-each-class-must-be)           | `classes(p)`, `.should().extend("app.db.Engine")`                        | nothing: the class itself is found, so leave it out |

Each takes `.do_not_reside_in("app/db.py")` for the place that may.

`classes(p)` is each `class` statement of your files, one in another class or in a function too. `have_name_matching` takes `pattern("…")`, a regular expression, and asks it of the class's own name, so a kind of class can be held to its folder:

```python
# shop/orders.py
class OrderRepository: ...


def in_memory():
    class OrderRepository: ...

    return OrderRepository
```

```python
# shop/repositories/customers.py
class NoCustomerError(Exception): ...


class CustomerRepository: ...
```

```python
# class_rules.py
from eess_py import classes, pattern, project

RULES = [
    classes(project()).that().have_name_matching(pattern("Repository$")).and_().do_not_reside_in("shop/repositories/**")
    .should().not_exist()
    .rule(id="repositories/at-home", because="a repository is looked for in one folder"),

    classes(project()).that().reside_in("shop/repositories/**").and_().have_name_matching(pattern("Error$"))
    .should().not_exist()
    .rule(id="repositories/no-errors", because="who catches an error imports no repository"),
]
```

```sh
eess check class_rules.py
```

```
Architecture Violation [1 of 3]

  Rule: repositories/at-home — classes that have name matching /Repository$/ and do not reside in 'shop/repositories/**' should not exist

  `OrderRepository` should not exist
  shop/orders.py:2 — OrderRepository
…
  `in_memory.<locals>.OrderRepository` should not exist
  shop/orders.py:6 — in_memory.<locals>.OrderRepository
…
  `NoCustomerError` should not exist
  shop/repositories/customers.py:2 — NoCustomerError
…
✗ eess — 2 rules across 1 file · 2 of 2 rules failing · 3 violations (60ms)
```

- **A finding names a class as Python does**, by its `__qualname__`: `Order.Meta`, `in_memory.<locals>.OrderRepository`. `.excluding("Order.Meta")` takes that name, and leaves `Order` asked. The pattern is asked of the last part alone, `Meta`.
- **`\w`, `\W`, `\d` and `\b` know ASCII letters and digits alone**, so `pattern(r"^\w+Repository$")` passes over `class ÅrRepository`. `pattern(r"^[\p{L}\w]+Repository$", "u")` finds it: `\p{L}` is any letter, where the flag `u` is given.
- **A pattern that fits no class passes**, as a misspelt folder does under [`not_exist()`](#no-broad-handler). Where there must be such classes, say so in a rule beside it: `classes(p).that().have_name_matching(pattern("Repository$")).should().expect_non_empty()`.
- **What makes a class without a `class` statement is not seen**, as `collections.namedtuple` does. That is a call: `calls(p).that().call("collections.namedtuple")`.

### What a class extends

`extend("shop.db.Base")` keeps the classes that have `shop.db.Base` as a base, directly or through another class, whatever name a file gives it. The class itself is not among them.

```python
# shop/db.py
from sqlalchemy.ext.automap import automap_base


class Base: ...


Reflected = automap_base()
```

```python
# shop/invoices.py
from shop import db


class Order(db.Base): ...


class Invoice(Order): ...


class SalesReport(db.Reflected): ...
```

```python
# model_rules.py
from eess_py import classes, project

RULES = [
    classes(project()).that().extend("shop.db.Base").should().not_exist()
    .rule(id="models/no-old-base", because="the old base goes with the next release"),
]
```

```sh
eess check model_rules.py
```

```
Architecture Violation [1 of 3]

  Rule: models/no-old-base — classes that extend 'shop.db.Base' should not exist

  `Order` should not exist
  shop/invoices.py:5 — Order
…
  `Invoice` should not exist
  shop/invoices.py:8 — Invoice
…
  whether a class extends `shop.db.Base` is not known: `shop.db.Reflected` is a value, and which class that is, its source does not say (1 class waits on it: `shop.invoices.SalesReport`)
  shop/db.py:8 — Reflected
…
  Fix: Name `shop.db.Reflected` too, and each class under it is selected, or leave the classes that wait on it out with `do_not_reside_in(…)`. No waiver applies to this.
…
✗ eess — 1 rule across 1 file · 1 of 1 rule failing · 3 violations (60ms)
```

- **A base that cannot be followed fails the rule**, where the class it leads to might be the one you name. It is said once, where the base is bound or at the first class that needs it, however many classes wait on it, and it names two of them. A class with another base that does lead there is selected, and nothing is asked of it. What the class you name extends cannot extend it: with `class Dated(Reflected)` in `shop/db.py`, `extend("shop.db.Dated")` asks nothing of `Reflected`.
- **A base of a package is no question where you name a class of your own.** Its source is not read, so there is one thing to know: a plugin that you have installed may extend your class, and a class of yours under the plugin's is then not found. Name the plugin's class too: `extend("shop.db.Base", "shop_plugin.Plugged")`. Where you name a package's class, `extend("httpx.Client")`, the source of each package that is installed is read for what its classes extend, so a class under another package's subclass of it is found. A package that is not installed fails the rule once, where one of its classes might lead there, and the finding says to install it.
- **Python's own classes can be named**, `extend("Exception")` and `extend("enum.Enum")`, and `class Status(models.TextChoices)` is found under the second. What the builtins and Python's other compiled classes extend is in no source, so it is asked of the interpreter that runs the rules, and a module that this interpreter cannot import is said, with the reason. `extend("object")` is refused: every class extends it.
- **A class that Python has twice is one of the two.** `datetime` takes its classes from a compiled module, or from one written in Python where that is not there, and no source says which it took. A class with `datetime.datetime` as a base is therefore not known to extend `datetime.date`. Name both: `extend("datetime.date", "datetime.datetime")`. The same goes for `typing_extensions.Protocol`, which is `typing.Protocol` from Python 3.14 on and a class of its own before: name the two.
- **A name that names nothing fails the rule**, as a misspelt one does, and so do a module and a function. A class of a package that no environment installs is declared, [`.expect_missing("absent.orm.Model")`](#declaring-a-package-missing).
- **What only behaves as a subclass is not one.** `Base.register(Order)`, a `Protocol` that a class fits, and what a decorator or a metaclass adds are written as no base, and `type("Order", (Base,), {})` is a call.

### What each class must be

After `should()` the same two words ask instead of selecting: that each class extends a base, and that its name fits.

```python
# shop/stores.py
class Store: ...


class DiskStore(Store): ...


class Cache(DiskStore): ...


class MemoryStore: ...
```

```python
# store_rules.py
from eess_py import classes, pattern, project

RULES = [
    classes(project()).that().reside_in("shop/stores.py")
    .should().extend("shop.stores.Store").and_should().have_name_matching(pattern("Store$"))
    .excluding(pattern("^Store$")).expect_all_excluded()
    .rule(id="stores/one-base", because="whoever holds a store calls what `Store` has"),
]
```

```sh
eess check store_rules.py
```

```
Architecture Violation [1 of 2]

  Rule: stores/one-base — classes that reside in 'shop/stores.py' should extend 'shop.stores.Store' and have name matching /Store$/

  `MemoryStore` does not extend `shop.stores.Store`
  shop/stores.py:11 — MemoryStore
…
  Fix: Write `shop.stores.Store` as a base of the class, or of one that it extends.
…
  `Cache` does not have a name matching `pattern("Store$")`
  shop/stores.py:8 — Cache
…
✗ eess — 1 rule across 1 file · 1 of 1 rule failing · 2 violations (60ms)
```

- **The base itself does not extend itself**, so it is left out here by its name. `.expect_all_excluded()` says that it may be all that the rule finds: without that, a rule whose every finding is excluded fails. A base with a file of its own can be left out by that file: `.do_not_reside_in("shop/stores/base.py")`.
- **Of several names one is enough**: `should().extend("shop.db.Base", "shop.db.Reflected")` passes a class under either.
- **A base that cannot be followed fails the rule here too**, once, with how many classes wait on it. Install the package that it comes from, or leave those classes out by their folder.

### Predicates of your own, combined

A predicate of your own is a function of one element (`define_predicate()`), and `and_()`, `or_()` and `not_()` make one predicate of several, as the three of those names do in TypeScript. Each dialect has them. Here they are eess-py's, over the functions of a module:

```python
# app/stock.py
def get_price(item: str, cached: bool = True) -> float: ...
def get_stock(item: str) -> int: ...
def is_listed(item: str): ...
def _get_raw(item: str, cached: bool): ...
def reserve(item: str, urgent: bool) -> None: ...
```

```python
# query_rules.py
from eess_py import Function, and_, define_predicate, functions, not_, or_, project


def asks(function: Function) -> bool:
    return function.name.lstrip("_").startswith(("get_", "is_"))


def is_private(function: Function) -> bool:
    return function.name.startswith("_")


def takes_a_flag_by_place(function: Function) -> bool:
    return any(param.annotation == "bool" and param.kind == "positional-or-keyword" for param in function.params)


def says_no_return(function: Function) -> bool:
    return function.returns is None


QUERY = define_predicate("ask", asks)
PRIVATE = define_predicate("are private", is_private)
BY_PLACE = define_predicate("take a flag by place", takes_a_flag_by_place)
UNTYPED = define_predicate("say nothing of what they return", says_no_return)

RULES = [
    functions(project()).that().reside_in("app/**")
    .and_().satisfy(and_(QUERY, not_(PRIVATE), or_(BY_PLACE, UNTYPED)))
    .should().not_exist()
    .rule(id="app/plain-queries", because="a query is read at its call, which shows no flag and no type"),
]
```

```sh
eess check query_rules.py
```

```
Architecture Violation [1 of 2]

  Rule: app/plain-queries — functions that reside in 'app/**' and ask and not (are private) and take a flag by place or say nothing of what they return should not exist

  `get_price` should not exist
  app/stock.py:2 — get_price
…
  `is_listed` should not exist
  app/stock.py:4 — is_listed
…
✗ eess — 1 rule across 1 file · 1 of 1 rule failing · 2 violations (77ms)
```

The rule's sentence joins the words of each predicate, `not_()`'s in brackets, and the two findings are `get_price`, for its flag, and `is_listed`, for its return. The functions are asked in the order written, each once of a function of the project, and none after the one that decided: `takes_a_flag_by_place` is never asked of `reserve`, which `asks` said no of, nor `says_no_return` of `get_price`.

A function that cannot judge what it is given raises `CannotJudge("why")`, and a combination then has three answers. A "no" decides `and_()` and a "yes" decides `or_()`, whatever another function could not judge; where none decides, the function is a finding with each "why", which nothing waives. `not_()` of what cannot be judged cannot be judged either. Whatever else one of the functions raises, and an answer that is neither `True` nor `False`, refuses the rule by that function's name, as it does of a predicate alone.

## What a Python host refuses

What only Node can answer is refused by name, and the refusal fails the run: no other engine answers in its place, and no Node is started for it ([ADR-027](https://github.com/NielsPeter/eess/blob/main/adr/027-every-host-language-writes-every-dialect.md), clause 5). What Python does not have at all is not offered, so Python itself says that the name is not there.

**Refused by name, where it is called.** Each raises `Refused` with the reason `rule-kind-not-ported`:

- `mermaid_parser()` of `eess_mermaid`. It asks the npm package `mermaid`, which only Node runs.
- The functions of `eess_crossvalidate` that bind a TypeScript project: `adr_citations_resolve()`, `cited_scenario_sites()`, `diagram_matches_code()`, `embedded_diagrams_match_code()`, `scenario_exemptions_current()`, `scenario_test_stats()`, `scenario_tests_resolve()` and `scenarios_covered()`. No rule file in Python names a project of eess-ts's.

In `eess check` a refusal is a finding of the rule file, which then enforced nothing:

```python
# parser_rules.py
from eess_md import code_blocks, corpus, parse_code_blocks
from eess_mermaid import mermaid_parser

parsed = parse_code_blocks(corpus(roots=["docs/**/*.md"]), language="mermaid", parser=mermaid_parser())

RULES = [
    code_blocks(parsed).should().parse()
    .rule(id="docs/mermaid-parses", because="a diagram that does not parse is drawn as an error"),
]
```

```sh
eess check parser_rules.py
```

```
Architecture Violation [1 of 1]

  Rule: eess: rule file

  mermaid_parser() is refused in this rule file, so it enforced nothing in this run: eess-native declined rule "mermaid_parser()" (rule-kind-not-ported): it asks the npm package `mermaid`, which only Node runs. A class diagram is read here by eess's own grammar: write `classes(diagram("docs/a.mmd"))`, or keep the rule that asks Mermaid itself in a rule file in TypeScript
No other engine answers in its place.
  parser_rules.py:5 — mermaid_parser()
  Fix: Correct what the refusal names in this rule file: a rule eess cannot judge as written is refused, which no edit to the code it checks can clear.

✗ eess — 0 rules across 1 file · 1 of 0 rules failing · 1 violation (82ms)
```

Called from a script or a test, it is the exception:

```python
# check_code.py
from eess_crossvalidate import diagram_matches_code
from eess_mermaid import diagram

diagram_matches_code(diagram("docs/shop.mmd"), "tsconfig.json")
```

```sh
python check_code.py
```

```
…
eess.Refused: eess-native declined rule "diagram_matches_code" (rule-kind-not-ported): it binds a project of eess-ts's, which no rule file in Python names: keep it in a rule file in TypeScript
No other engine answers in its place.
```

**Not offered.** The name is not in the package, so Python raises its own `ImportError` or `AttributeError`, and `eess check` reports a rule file that could not be evaluated. The names below are TypeScript's, as its guides write them:

- **eess-ts.** There is no `eess_ts`: rules about TypeScript code are written in TypeScript.
- **Questions about a corpus or a finding**, which no rule is written with: eess-md's `resolveLink()`, `resolveFieldValue()`, `collectMentions()`, `collectTaskItems()`, `findState()`, `ledgerStats()` and `matchTableRows()`, and eess-crossvalidate's functions that count, such as `tableErStats()`. A function of your own is handed each element as a record, and `.violations()` says what a rule found.
- **`.severity()`**: `.check()` and `.warn()` are the two.
- **`diffAware()` and `withBaseline()`**: a baseline is the command line's, `eess baseline` and `eess check --baseline`; see [A rule over what already breaks it](#a-rule-over-what-already-breaks-it).
- **What a preset is written with**: `dispatchRule()`, `finishPreset()`, `reportViolations()`, `collectResult()` and `mergeCollectResults()`. A preset of your own in Python is a function that returns its rules for `RULES`.
- **The globs of a predicate written by hand**: `globAnyOf()`, `globNode()` and the option `globs`. A glob is given to a filter of eess's own.
- **Two more options**: `signal`, which is JavaScript's `AbortSignal`, and `declarationSpelling`.

**Refused as it is written.** An option you do not want is left out. `None` is no value for one, and the call raises a `TypeError` on its line: "`depth` is `None`, which is no value: leave it out, or give it one".

**A function of yours that cannot judge.** In `eess_gherkin`, `eess_mermaid` and `eess_crossvalidate`, a predicate, a condition or a function of yours that raises `CannotJudge` refuses the rule by the name `cannot-judge-not-taken`: the engine has no finding to make of it there, so the function answers of every element, or a filter of eess's own leaves out what it cannot judge.

**Another machine.** The engine is built for Linux (x64 or arm64, glibc 2.28 or later) and macOS (arm64). Anywhere else `eess-binding` installs without it, and every request is refused by the name `no-binary-for-this-platform`.
