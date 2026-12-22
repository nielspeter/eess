# Bug 0850: a package's own name, set through a function's globals or by an importer, is read as its submodule

## Status

- **State:** Fixed — 2026-12-22, on the branch `eess-py-stores`: a name the project's code sets on a package is not known to an import that takes it, on both sides.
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

**A name set on a module counts where two things are certain:** what it is set on is that module by an import, and the name is written out.
What is not certain is not read, and an import then takes what it took before: a known false green, each form of it measured in
[bug 0853](../0853-a-module-handed-on-as-a-value-gains-a-name-unseen.md).

- **A new fact, `stores`:** each name, written out, that a module sets on what a dotted name gives, `{ "line", "reference", "name" }`. A
  reference holds the name's parts and what they resolve to, so a store names the reference it is set on by its index, as `aliases` does. It
  holds an attribute an assignment, a `for`, a `with` or a comprehension sets, the builtin `setattr(pkg, "x", …)`, and what is put in
  `pkg.__dict__`, `vars(pkg)` or a function's `f.__globals__`: an item assigned, `setdefault("x", …)`, and each name that `update(x=…)` or
  `update({"x": …})` writes. An annotation alone sets nothing, nor does another augmented assignment, which changes what is there.
  - Only the builtin `setattr`, by its name or its module's. A method of that name is its object's: pytest's `monkeypatch.setattr` undoes
    itself after each test, so it says nothing of what the application imports.
- **What it is set on** is asked of what the names walk says a name is whatever a rule asks for (`Ground`), never of how it is written:
  the one module that every way of the name and every order of the roots gives, with nothing beside it that is a value, a definition, doubted or not known. So
  `app = FastAPI()` in a package `app` is no module, and `app.config = {}` sets nothing on it. Nor is a module whose package gives its name to
  something else (`from .app import app` beside `app/`, the usual layout of a Flask project).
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

**Whether the code that sets the name has run is not asked.** So a test that puts another thing in the module's place is told of, also one
that puts the old one back after itself (`pkg.util = Fake()` … `pkg.util = old`, or `pkg.util = importlib.reload(pkg.util)`), where
`monkeypatch.setattr`, which does the same, is not.

**What becomes a pass.** `from m import x`, where `m` is a module of the project, or a package, that has neither the name nor a module of
it, was told "correct the name", whatever the rule asked. Where other code of the project writes `m.x = …`, the import runs `m` and no other
module, so the rules that ask only which module it is now pass: `notImport(modulesNamed("os.path"))`, `notImport(thirdParty())`,
`notImport(stdlib())` and `onlyImport(modulesNamed("m"))`. A rule about files still tells of it. **So a mistyped name is no longer told of by
those four, where other code sets that same mistyped name on the module.** A name it sets by `globals()` itself was read so already
([bug 0842](./0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md)).

### Two forms of it that were taken back

Each counted more, was right by Python's shapes and gave false reds on real code; each of these is a recorded case now.

- **Any read of a function's or a frame's globals** made a module one that may give itself any name: 134 new findings on code that is right, in
  11 of 327 projects (`rich/traceback.py`, `loguru/_logger.py`).
- **What may be the module, by any name.** A computed name (`setattr(pkg, name, 1)`) stood for each name, and what a name may be counted as the
  module, how it is written among it. A registry that sets classes on its package (nova has one, and imports from that package 431
  times), a variable called as a package (`app = FastAPI()`), and `f.__globals__.update(threading=…)` on another's function (ansible-core) were
  red. The 327 projects had none of the three: they are packages, and an application is where a variable is called `app` or `bot`.

**On real code:** @CORPUS@

**Proof**

- Nine rules over `fixture/stored` in the set `identity`, recorded by the evaluator on 3.12 to 3.15. Of 69 imports 35 must be red, and the
  engine before read 32 of those green; the relative import after a `__package__` set through a function's globals passed too. The 34 that
  must stay green are the forms above: a variable, a parameter, a class or a function called as the package, a registry, a facade's `*`, a
  `__getattr__`, `monkeypatch.setattr`. No other recorded rule moved in the fifteen sets, and no other recorded fact.
- The fact by Python's `ast`, in `py-facts` (`stores.py`, `stores_star.py`).
- @ROWS@ sabotage rows, each red.
- The random step makes a package whose name is set from elsewhere, in fourteen ways, of which seven set nothing on it by that name: two of them
  call an object of their own as the package. @RANDOM@

Deferred: the ways of setting a name that are not read, and what the names walk says of such a name → [bug 0853](../0853-a-module-handed-on-as-a-value-gains-a-name-unseen.md)
