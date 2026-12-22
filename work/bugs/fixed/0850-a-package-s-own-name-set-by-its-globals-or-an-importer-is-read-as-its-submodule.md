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

Decided by Python first: 53 shapes, each run by CPython 3.12 to 3.15, which agree on every one. What is left is recorded with what was
measured of it in [bug 0853](../0853-a-module-handed-on-as-a-value-gains-a-name-unseen.md).

- **A new fact, `stores`:** each name a module sets on what a dotted name gives, `{ "line", "reference", "name" }`. A reference holds the
  name's parts and what they resolve to, so a store names the reference it is set on by its index, as `aliases` does. It holds an attribute
  an assignment, a `for`, a `with` or a comprehension sets, the builtin `setattr(pkg, "x", …)`, and what changes a dictionary of names,
  `pkg.__dict__` or `vars(pkg)`: an item assigned, `setdefault`, `update`, `|=`; not an annotation alone, nor another augmented assignment,
  which changes what is there.
  - A name that is not written out (`setattr(pkg, name, 1)`) is `null`, and stands for any. In real code that is the common form: of the
    27,867 files of the wide comparison, 33 calls of `setattr` on an imported name have a computed name and 14 a written one.
  - The globals of a function or a frame (`f.__globals__["x"] = …`, `f_globals`, `f_locals`) are the names of the module they are written
    in: a store whose reference is `null`. Reading them says nothing: the first form of this fix took any read of them as a module that may
    give itself any name, and so refused every relative import of `rich/traceback.py`, `loguru/_logger.py` and nine projects more, 134
    findings on code that is right.
  - Only the builtin `setattr`, by its name or its module's. A method of that name is its object's: pytest's `monkeypatch.setattr` undoes
    itself after each test, so it says nothing of what the application imports.
- **The reading** (`Modules::set_on`, the evaluator's `set_on`): of what an import takes of a module that has the name by nothing in it,
  whether some code of the project sets that name on it, by what the names walk says the reference is, or may be. It is then not known, so
  either of the two may be what is imported. Only toward not known. Whether that code has run is not asked: in two of the cases it has not,
  and Python takes the submodule.
  - **Asked last,** where neither the module's statements nor its `*` imports bind the name. What a facade's `*` gives is the facade's,
    whatever a test sets on it (`pkg.run = fake`). It is asked of the modules those `*` imports take from too, for what is set on one of
    them is what the `*` takes. Where the package holds a module of the name, a `__getattr__` settles nothing: what is set comes first.
  - A package with no `__init__` is asked as well: it binds nothing itself, and what is set on it an import takes all the same.
- **The finding says what set the name,** and the remedy: "`src/boot.py:4` sets `db` on `pkg`, so this import may take that and not the module
  `pkg.db`; import the module as `pkg.db`". The file it is about is right as it stands, and nobody would look for the cause in another. Of
  several, the surest is named: what is the module for certain, then a name that is written out, then the first by file and line.
- **`__package__` through a function's globals** makes a module's relative imports not known, as [bug 0846](./0846-a-package-a-module-sets-through-its-globals-is-not-read.md)
  decided for `globals()`.
- **`may_add`** reads `pkgutil.resolve_name`, which gives a module as `importlib.import_module` does. One of the wide comparison's files uses it,
  and no finding moved by it.
- **Not where the names walk asks.** The walk asks what an import takes too, to say what a name is, and what sets a name on which module is
  what the walk says: the one would ask the other without end. A flag would make an answer depend on who asked first, and the walk's answers
  are kept. So the question carries it (`Written::stores`), and the walk never asks it, whoever asks the walk.
- **What must stay as it was:** `self.x = …`, a parameter's, an object's, a class's, another module's and an installed module's name of the
  same word change nothing, nor does a module that only reads a function's or a frame's globals.

**On real code:** three rules over 327 projects (four applications, a monorepo's packages and every package installed for them; 27,055
modules), judged by the engine before and after: `onlyImport` of anything the project, the standard library or what is installed has; the
same of the project's modules but its packages' own; and `beFreeOfCycles`. 157,672 findings before, the same after, word for word: none new
and none gone. The first form of this fix gave the first of the three rules 134 new ones, all on code that is right, in 11 projects.

@PROOF@

Deferred: the ways of setting a name that are not read, and what the names walk says of such a name → [bug 0853](../0853-a-module-handed-on-as-a-value-gains-a-name-unseen.md)
