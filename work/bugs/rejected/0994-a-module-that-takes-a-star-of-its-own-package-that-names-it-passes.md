# Bug 0994: a module that takes a `*` of its own package, whose `__all__` names it, passes

## Status

- **State:** Rejected — 2026-12-25, out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25): the module fails the first time it is imported, whichever module is first, and code that Python cannot import is not eess-py's to judge. The random comparison no longer stops on it: a project that Python itself refuses to load for a module half run is left out of it, counted.
- **Severity:** High by the board's scale, for it is a false pass of `be_free_of_cycles()`. Not met: of the 106,667 modules on disk in the corpus, 41 take a `*` of a package over them as they load, and none of
  those packages names the way to that module in its `__all__`. Nobody can ship it either: the module fails the first time it is imported, whichever module is first.
- **Origin:** self-found · the random rules of eess-py's continuous integration, seed 562654775, project 71, on a change that reads no import
- **Reported:** 2026-12-23

## Symptom

```python
# lib/__init__.py
__all__ = ["core"]
# lib/core.py, or lib/core/__init__.py
from lib import *
```

`modules(project()).should().be_free_of_cycles()` is green. Python 3.12 to 3.15 refuse `import lib.core`:
`AttributeError: cannot access submodule 'core' of module 'lib' (most likely due to a circular import)`. `import lib` alone loads, for it does not run `core`.

| In `lib/__init__.py`                            | In `lib/core.py`                                 | Rule      | Python 3.12 to 3.15 |
| ----------------------------------------------- | ------------------------------------------------ | --------- | ------------------- |
| `__all__ = ["core"]`                            | `from lib import *`                              | **green** | raises              |
| the same, and `core = 1` where `not __name__`   | the same                                         | **green** | raises              |
| `__all__ = ["core"]`, then `from . import core` | the same                                         | a finding | raises              |
| `from . import core`, then `__all__ = ["core"]` | the same                                         | a finding | loads               |
| `__all__ = ["core"]`                            | `import lib.other`, which has the `*`            | a finding | raises              |
| `__all__ = ["core"]`, then `core = 1`           | `from lib import *`                              | green     | loads               |
| no `__all__`                                    | the same                                         | green     | loads               |
| `__all__ = ["core"]`                            | `from lib import core`                           | green     | loads               |
| the same                                        | the `*` in a `try` that catches `AttributeError` | green     | loads               |

`from lib import core` loads because Python then looks in `sys.modules` for a module that the package has no name for; it does not for a `*`.

The random comparison stops on it: `random_rules.py` runs each import by Python, and the evaluator reads this one as `lib` and `lib.core`, both there. It has the message
"imports Python runs otherwise than the evaluator reads them". A run of it can be red on this again with another seed; five other seeds, of 80 projects each, did not meet it.

## Root cause

The `*` is rightly read as an import of `lib.core`, the module it stands in: `not_import(modules_named("lib.core"))` finds it. A module that imports itself is on no cycle by the rule's own decision
(`leads_back`, `native/crates/eess-py-native/src/cycles.rs`), as in [bug 0980](./0980-a-package-that-reads-itself-through-its-parent-passes.md), where a read asks for the module through its parent. That is right of `import lib.core` in
`lib/core.py`, which loads, and wrong of what asks the package for a name it does not have before the module has run to its end. One decision closes both.

It was there before [bug 0854](../fixed/0854-a-name-a-star-gives-only-where-a-package-s-own-module-is-there-is-read-as-given.md), [bug 0973](../fixed/0973-a-name-set-on-what-one-order-of-the-roots-gives-is-read-as-set-on-nothing.md) and
[bug 0979](../fixed/0979-a-circular-import-by-a-read-of-a-package-passes.md), and none of them changes it: the evaluator of each reads this project the same way.

## Verification

- [x] dropped-on-purpose — code that Python cannot import is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Red first, through `.check()`: the first two rows of the table, on Python 3.12 to 3.15.
- [x] dropped-on-purpose — code that Python cannot import is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Green still: the last four rows.
- [x] dropped-on-purpose — code that Python cannot import is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): The random comparison is green on project 71 of seed 562654775, as `eess-py` at a4f7ae29 draws it.
