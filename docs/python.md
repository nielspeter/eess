# Python dialect: `eess-py`

Rules about Python code, written in Python. In the making, and not on PyPI yet.

Start with the [README](https://github.com/NielsPeter/eess/blob/main/packages/py/README.md): it takes you from nothing to a rule that fails, in `eess check` and in pytest. This page is what comes next: a set of rules to start from, and what each finds and does not see. What no step says, a function of your own does ([A rule of your own](https://github.com/NielsPeter/eess/blob/main/packages/py/README.md#a-rule-of-your-own)).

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

```sh
uv run eess check tools/eess/arch_rules.py
```

## Where the rules run

In the environment your code runs in: eess-py looks up each import where that interpreter would. Install every package the project imports, the optional ones too, for a rule cannot tell what an uninstalled package is. `eess check` says under its summary which environment that was, which imports it holds nothing for, and which folders it left out.

- A package a rule names and nothing installs fails the rule. Where that is meant, say so: `.expect_missing("psycopg")`. It is about the environment, so a rule may need it on one machine and not on another.
- That Python reads your files too, by its own grammar: `class Box[T = int]` is a syntax error for 3.12 and not for 3.13. The finding names the version, so run the rules by the Python the code is written for.
- `PYTHONPATH` is not read, nor a path that a `conftest.py` adds. Name such a folder: `project(".", script_dirs=["scripts"])`.
- What a build generates has to be there before the rules run.
- Where a script or a coding agent edits and runs again within a second, set `PYTHONDONTWRITEBYTECODE=1`. Python can miss an edit that fast in a module it imports: a helper of the rule file, or the rule file itself under pytest.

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

What is still said, as a finding that nothing waives, is what is missing or left open by the source itself: a package that is not installed, a file that does not parse, a name bound in a `try` and again in its `except`, an `__all__` that is put together, two roots that hold a module of one name, and a name that comes from a module of your own that is not read (one that does not parse, or is not UTF-8), by an import of the name or by a `*` import.

A rule that a project can switch on to flag such code, so that it is seen where it is not wanted, is planned for after the first release.

## What each rule finds

In the examples a finding stands on each line marked `found`, and on no other. A line marked `not seen` does what the rule forbids, and passes.

What holds for all of them: a name is followed through its imports, through `as` and an assignment, and through the project's own modules. It is not followed through what an object, a list or a dict holds, through a parameter, or through a text. These are the common forms, not every one.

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

What eess-py finds and cannot read is covered too. A module of yours that does not parse, or is not UTF-8, fails the rules itself; once `ignore` leaves it out, or the rule selects other files only, a name that comes from that module is not judged, whatever the name is and whether an import names it or a `*` import takes it: the finding says that the module is not read. Correct the file, or run the rules on the Python that it is written for.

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

`contextlib.suppress` is a call, so ban it as one: `.not_call("contextlib.suppress")`. That bans `suppress(FileNotFoundError)` too.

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

The fields of classes. Without `.are_class_fields()` the rule asks a hint of every name at the top of a module too. The members of an enumeration are not asked, unless its base is another package's (Django's `TextChoices`).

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
