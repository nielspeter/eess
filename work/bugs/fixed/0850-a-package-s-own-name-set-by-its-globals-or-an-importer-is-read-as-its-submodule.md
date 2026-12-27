# Bug 0850: a package's own name, set through a function's globals or by an importer, is read as its submodule

## Status

- **State:** Fixed — 2026-12-22, on the branch `eess-py-stores`: a name the project's code sets on a package is not known to an import that takes it, on both sides. This closes the half of the symptom where what is set is written out (`util = 1`, `None`, a dictionary); where a call or a name gives it (`pkg.util = make()`), or the name is computed, the false green is still there and is [bug 0853](../0853-a-module-handed-on-as-a-value-gains-a-name-unseen.md)'s.
- **Severity:** Medium. Measured: a false green. A rule that allows only the submodule passes, while Python binds the package's own
  name, never loads the submodule, and runs the package's `__init__`, which the rule does not allow. Pre-existing: the base reads the
  same.
- **Origin:** self-found · the second re-check of pull request #401 (its R1), 2026-12-19
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-22

## Symptom

[Bug 0842](./0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md) reads a package's own name as not known where
the package may give itself names (`may_add`: `globals()`, `exec`, the module object, …). Its list misses ways Python's data model
gives the name, and no list in the package can see a name another module sets on it:

```python
# u_own_fg/__init__.py
def _f():
    pass


_f.__globals__['util'] = 1
```

```python
# u_own_helper/__init__.py
import helper2

# helper2.py
import u_own_helper
u_own_helper.util = 1
```

Each package also has a submodule `util.py` (`x = 1`). Python 3.13 binds `1` on `from u_own_fg import util` and on
`from u_own_helper import util`, and loads neither submodule. On this branch's engine:

| rule over `from <package> import util`           | `u_own_fg`                      | `u_own_helper`                  |
| ------------------------------------------------ | ------------------------------- | ------------------------------- |
| `onlyImport(files("src/<package>/util.py"))`     | **green**                       | **green**                       |
| `onlyImport(files("src/<package>/__init__.py"))` | red: "imports `<package>.util`" | red: "imports `<package>.util`" |

The evaluator reads the same, and Python's run of the imports (`ran_as_found`) flags both.

## Reproduction

The reviewer's sets `u_own_fg` and `u_own_helper` (above), in the form of `native/conformance/cases/py-rules/cycles`, judged by the
seam's `judge` example.

## Root cause

For what an import takes of a package's own name, a lack in the package's symbol table is read as the import of its submodule, unless
`may_add` says the package may add names. A function's `__globals__` is not on that list, and a name another module sets on the package
(`import pkg` / `pkg.x = 1`) cannot be seen from the package at all. Reading every lack as not known, as [bug 0842](./0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md) decided for a module
an import takes from, would make every import of a package's submodule a cause. So this needs a reading of its own.

## Fix

Decided by Python first: each shape run by CPython 3.12 to 3.15, which agree on every one.

**A name set on a module counts where what sets it is certain:** what it is set on is that module by an import, and the name is written out;
and, where the package has a module of that name, so is what it is given, a literal, a display, a comprehension or a lambda, and so no
module. What is not certain is not read, and an import then takes what it took before: a known false green, each form of it measured in
[bug 0853](../0853-a-module-handed-on-as-a-value-gains-a-name-unseen.md).

- **A new fact, `stores`:** each name, written out, that a module sets on what a dotted name gives, `{ "line", "reference", "name", "written" }`. A
  reference holds the name's parts and what they resolve to, so a store names the reference it is set on by its index, as `aliases` does. It
  holds an attribute an assignment, a `for`, a `with` or a comprehension sets, the builtin `setattr(pkg, "x", …)`, and what is put in
  `pkg.__dict__`, `vars(pkg)` or a function's `f.__globals__`: an item assigned, `setdefault("x", …)`, and each name that `update(x=…)` or
  `update({"x": …})` writes. An annotation alone sets nothing, nor does another augmented assignment, which changes what is there. `written` says whether
  what it is given is written out there.
  - Only the builtin `setattr`, by its name or its module's. A method of that name is its object's: pytest's `monkeypatch.setattr` undoes
    itself after each test, so it says nothing of what the application imports.
- **What it is set on** is asked of what the names walk says a name is whatever a rule asks for (`Ground`), never of how it is written:
  the one module that every way of the name and every order of the roots gives, with nothing beside it that is a value, a definition, doubted or not known. So
  `app = FastAPI()` in a package `app` is no module, and `app.config = {}` sets nothing on it. Nor is a module whose package gives its name to
  something else (`from .app import app` beside `app/`, the usual layout of a Flask project).
  [Bug 0973](./0973-a-name-set-on-what-one-order-of-the-roots-gives-is-read-as-set-on-nothing.md) turned one part of this, on 2026-12-23: the module that one order
  of the roots gives is enough, and the others need not agree. Python takes what is set wherever that order is the one, so the rule recorded as green here was a false green.
- **A function's globals** (`f.__globals__["x"] = 1`) are the module's own only where `f` is a function that the module defines, once, with no
  decorator, and gives nothing else. That sets its `__package__` too, which makes its relative imports not known, as
  [bug 0846](./0846-a-package-a-module-sets-through-its-globals-is-not-read.md) decided for `globals()`.
- **The reading** (`Modules::set_on`, the evaluator's `set_on`): of what an import takes of a module that has the name by nothing in it,
  whether some code of the project sets that name on it. It is then not known, so either of the two may be what is imported.
  - **Asked last,** where neither the module's statements nor its `*` imports bind the name. What a facade's `*` gives is the facade's,
    whatever a test sets on it (`pkg.run = fake`). It is asked of the modules those `*` imports take from too, for what is set on one of
    them is what the `*` takes. Where the package holds a module of the name, neither its own import of that module nor a `__getattr__` settles anything.
  - A package with no `__init__` is asked as well: it binds nothing itself, and what is set on it an import takes all the same.
  - Every file of the project is read for it, whether it lies under a root or not: a test folder beside `src` counts.
- **The finding says what set the name,** "`src/boot.py:4` sets `db` on `pkg`, so this import may take that and not the module `pkg.db`", and its
  `Fix:` is "Import the module as `pkg.db`." in place of what the condition always says. The file it is about is right as it stands, and nobody
  would look for the cause in another. Of several, the first by file and line is named.
- **Not where the names walk asks.** The walk asks what an import takes too, to say what a name is, and what sets a name on which module is
  what the walk says: the one would ask the other without end. A flag would make an answer depend on who asked first, and the walk's answers
  are kept. So the question carries it (`Written::stores`), and the walk never asks it, whoever asks the walk.

**Whether the code that sets the name has run is not asked.** So a test that writes `pkg.util = None` is told of, also where it puts the old
one back after itself. One that writes `pkg.util = Fake()` is not, nor what `monkeypatch.setattr` does.

**Nothing becomes a pass.** `from m import x`, where `m` is a module of the project, or a package, that has neither the name nor a module of
it, is not known, as before. Where other code of the project writes `m.x = …`, the finding now says that, in place of "correct the name": the
name is there if that has run by then. For a while such an import was read as one of `m` and no other module, and passed what asks only that.
duplicity showed what that loses: `from . import _librsync` lacks a module that is generated, and the line that sets the name is further
down in the same file, so it is never what the import takes. The cause was right. Of a cycle through an import that may take what is set, that import is told of, as not known, and the cycle's other imports no more.

### Three forms of it that were taken back

Each counted more, was right by Python's shapes and gave false reds on real code; each of these is a recorded case now.

- **Any read of a function's or a frame's globals** made a module one that may give itself any name: 134 new findings on code that is right, in
  11 of 327 projects (`rich/traceback.py`, `loguru/_logger.py`).
- **What may be the module, by any name.** A computed name (`setattr(pkg, name, 1)`) stood for each name, and what a name may be counted as the
  module, how it is written among it. A registry that sets classes on its package (nova has one, and imports from that package 431
  times), a variable called as a package (`app = FastAPI()`), and `f.__globals__.update(threading=…)` on another's function (ansible-core) were
  red. The 327 projects had none of the three: they are packages, and an application is where a variable is called `app` or `bot`.
- **What the name is given, whatever it is,** where the package has a module of that name. dask's test writes
  `dask.config = importlib.reload(dask.config)`, and Python answers `reload` with the very module: 34 imports of `dask.config` were red, and 33
  not known to the rule about cycles. twisted writes `twisted.internet.reactor = reactor`, a parameter: 304 imports were red and 299 not known,
  and 118 real cycles through `reactor.py` were lost behind them. The part that made them is out, whole, and not by a list of such calls. Where
  the package has no module of the name, whatever is given binds it, so the reason still names each (`base.dialect = pysqlite.dialect` in sqlalchemy).

**On real code.** One import rule and `beFreeOfCycles` over 314 projects (185 applications and 129 source distributions, 102,414 modules), by the engine
before and after: 343,820 and 127,126 findings, each the same number. **None is new, and none goes from red to green.** Two say another reason, and stay not known:

- `test/aaa_profiling/test_memusage.py:197` in sqlalchemy 2.1.10, `from sqlalchemy.dialects.sqlite.base import dialect`, was told "correct the
  name". The name is right: the package's `__init__` sets it (line 35) before any importer gets there, and Python gives it. The finding
  now names that line. It is still a finding that Python does not bear out, as before.
- `duplicity/librsync.py:66` in duplicity 3.2.2, `from . import _librsync`: Python raises `ImportError` there where the module is not
  generated, and the line that sets the name (77) runs after it. The cause is right, and still says to generate the module.

So the fix found no such import in these projects: the form it closes is right by Python and rare.

**Proof**

- Ten rules over `fixture/stored` in the set `identity`, recorded by the evaluator on 3.12 to 3.15. Of 70 files that import such a name 33 must be red, and the
  engine before read 30 of those green; the relative import after a `__package__` set through a function's globals passed too. The 37 that
  must stay green are the forms above: a variable, a parameter, a class or a function called as the package, a registry, a facade's `*`, a
  `__getattr__`, `monkeypatch.setattr`. No other recorded rule moved in the fifteen sets, and no other recorded fact.
- The fact by Python's `ast`, in `py-facts` (`stores.py`, `stores_star.py`).
- 76 sabotage rows, each red.
- The random step makes a package whose name is set from elsewhere, in fifteen ways, of which eight set nothing on it by that name: two of them
  call an object of their own as the package. Seeds 8511 and 8512, 80 projects each: 960 rules, none differs.

Deferred: the ways of setting a name that are not read, and what the names walk says of such a name → [bug 0853](../0853-a-module-handed-on-as-a-value-gains-a-name-unseen.md)
