# Bug 0967: a `__package__` that another module's code sets is not seen

## Status

- **State:** Rejected — 2026-12-25, out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25): a `__package__` that another module's code sets is a change made as the code runs. The owner had accepted it as a limit on 2026-12-23; the amendment states it.
- **Severity:** High by the board's scale, for it is a false green. Not met: none of the 102,701 Python files of the 314 projects of the reviews was found to do it, by the forms that its text can show.
- **Origin:** self-found · measuring what the second rule of [bug 0933](../fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md) lets pass
- **Reported:** 2026-12-23

## Symptom

```python
# src/helpers.py
import sys
def itself(name): return sys.modules[name]
def fix(name): sys.modules[name].__package__ = "other"
```

| the module                                                                                  | `from .util import WHO`, Python 3.12, 3.13, 3.14, 3.15 | eess-py |
| ------------------------------------------------------------------------------------------- | ------------------------------------------------------ | ------- |
| `helpers.fix(__name__)`                                                                     | `other`, `other`, `other`, `other`                     | known   |
| `getattr(helpers.itself(__name__), "__in" + "it__")("other.x")`                             | `other`, `other`, `other`, `other`                     | known   |
| `unittest.mock.patch.object(helpers.itself(__name__), "__pack" + "age__", "other").start()` | `other`, `other`, `other`, `other`                     | known   |

The first is set by the other module. In the others the other module hands over the module's own object, and the write goes by a name that is not written out, or by other code again.

[Bug 0883](../0883-a-package-that-another-module-sets-on-a-module-is-not-read.md) is the neighbour: there the other module has this one by its own import of it, and here it is handed over.

## Root cause

eess-py reads what a module's own code does to its names. What a call of another module's function does to them it does not follow, for a package as for any other name.

## What would close it

Reading a function of the project where a module calls it with its own name or its own object: whether it writes to a module that it is handed. It would not see a function of a library.
An author can import by the module's full name, which `__package__` does not touch. `docs/python.md` does not say so yet.

## Verification

- [x] Each run by Python 3.12 to 3.15, and the first three asked of eess-py as it is, alone in the module.
- [x] dropped-on-purpose — code that changes itself as it runs is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): A case for each, red first
