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

Designed, and decided by the coordinator on 2026-12-19: both parts below, as a pull request of its own from `eess-py`, after the one
that carries [bug 0846](./fixed/0846-a-package-a-module-sets-through-its-globals-is-not-read.md), [bug 0848](./fixed/0848-a-rule-s-target-bound-only-by-a-declined-import-is-read-as-there.md) and [bug 0849](./fixed/0849-a-type-a-call-declares-by-a-maker-a-star-gives-is-read-as-unhinted.md). A new fact is its own reviewable change.

- **(a) The package's own code, a reading only.** `may_add` also reads a reference whose last part is `__globals__`, `f_globals` or
  `f_locals` (a function's or a frame's globals), and the qualified `pkgutil.resolve_name`. The facts already hold each one as a
  reference, as they hold the `_convert_` that `may_add` reads today. Both sides change; the facts do not.
- **(b) Another module of the project sets the name: a new fact, `stores`.**
  - Each store has `line`, `col` and `parts`, the target's dotted name (`["u_own_helper", "util"]`).
  - There is one store per attribute an assignment, an augmented assignment or an annotated assignment sets, and one per
    `setattr(<dotted>, "<literal>", …)`.
  - If they fit the same fact cheaply, subscript stores on a `__dict__` (`P.__dict__["x"] = …`) are included.
  - The fact goes in the engine (`native/crates/eess-py-native/src/facts.rs`) and in Python's recorder
    (`native/conformance/record/py/facts.py`), with every facts case recorded again by Python's own `ast`.
- **The reading of (b).** It applies to what an import takes of package `P`'s own name `x`, where `P`'s table lacks `x`.
  - If a file of the project stores `x` on `P`, the import's binding is not known (`Unknown`), never `Yes`: the store may not have run
    before the import. A store is on `P` where its leading part resolves to `P` by that file's imports, by the names walk that
    resolves a reference today.
  - The reading is built once per run, as an index over the project's stores keyed by module.
  - Only a submodule whose name some file of the project stores on its package becomes a cause. Every other submodule import reads as
    before.
  - It moves readings only toward not known.
- **Both probes become cases**, decided by Python. The generator makes both shapes: `import {t}` with `{t}.{m} = 1` aimed at the
  package's own name, and `_f.__globals__`. A sabotage row guards each new branch.
- **Limits, kept as Draft limits of this record, not dropped:**
  - stores from code outside the project's roots (an installed package, a test folder not among the roots);
  - `vars(P)[…]`, and `P.__dict__[…]` where it does not fit the fact;
  - a module object reached through `sys.modules[…]` or a call's result.

## Verification

- [ ] Red test written first, by Python: both rules above, as cases
- [ ] The random generator makes both shapes
