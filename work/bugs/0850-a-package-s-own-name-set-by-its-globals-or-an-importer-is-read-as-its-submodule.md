# Bug 0850: a package's own name, set through a function's globals or by an importer, is read as its submodule

## Status

- **State:** Draft
- **Severity:** Medium. Measured: a false green. A rule that allows only the submodule passes, while Python binds the package's own
  name, never loads the submodule, and runs the package's `__init__`, which the rule does not allow. Pre-existing: the base reads the
  same.
- **Origin:** self-found · the second re-check of pull request #401 (its R1), 2026-12-19
- **Reported:** 2026-12-19

## Symptom

[Bug 0842](./fixed/0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md) reads a package's own name as not known where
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
(`import pkg` / `pkg.x = 1`) cannot be seen from the package at all. Reading every lack as not known, as [bug 0842](./fixed/0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md) decided for a module
an import takes from, would make every import of a package's submodule a cause. So this needs a reading of its own.

## Fix

Not designed. Two parts, each decided by Python:

- `__globals__`, and any other form of the data model the list misses, read as the package giving itself names;
- an attribute the project's own code sets on the package (an assignment to `pkg.x` where `pkg` is bound to it, or `setattr` on it)
  read as a binding of that name.

Part of the fix is the generator: it makes neither shape.

## Verification

- [ ] Red test written first, by Python: both rules above, as cases
- [ ] The random generator makes both shapes
