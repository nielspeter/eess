# Bug 0992: a package that touches `builtins` is said to bind its own modules otherwise

## Status

- **State:** Fixed — 2026-12-25, out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25): the guess that a package which reads `setattr`, `globals()` or `locals()` may give itself any name is gone, so each of those three bodies is read as it is written, and the import is on the cycle. The fourth body, a module-level `__getattr__` alone, is the source as written and stays a doubt: [bug 1005](../1005-a-package-with-a-getattr-is-said-to-bind-its-own-modules-otherwise.md).
- **Severity:** Medium: a cause where the answer is known, never a pass. 2,954 of the 30,442 causes of the cycle rule over 314 projects give this reason, in 61 of them, and most of those looked at are not so.
- **Origin:** self-found · thirty causes drawn by lot while building [bug 0979](./0979-a-circular-import-by-a-read-of-a-package-passes.md)
- **Reported:** 2026-12-23
- **Scope:** eess-py: `be_free_of_cycles()`, of a `from` import of a module of such a package, and of a read of it through an import.

## Symptom

```python
# app/__init__.py
import builtins

setattr(builtins, "__app__", 1)
# app/orders.py
from app import money
# app/money.py
import app.orders
```

"what `from app import money` imports is not known: `app` may bind that name to something else than its module `app.money`". Without the `setattr` it is the finding that it should be: "`from app
import money` is in an import cycle". Python 3.12 to 3.15 give `app.orders` the module `app.money`. `not_import(files("app/money.py"))` says so as well, of the same line.

Three more bodies of `app/__init__.py` do the same, and in each Python gives the module:

- `globals()[name] = importlib.import_module(f"{__name__}.{name}")` in a `__getattr__`, which gives a name nothing but its module. The `__getattr__` alone is enough, with no `globals()`.
- `_go(locals())`, where `_go` does nothing with what it is handed.
- `setattr` on any object of its own, in a lambda or in a class's `__setattr__`.

## Root cause

`may_add_by` (`native/crates/eess-py-native/src/defined.rs`) asks whether a module reads `setattr`, `globals`, `locals` or one of eight more at all, and not what they are given ([bug
0842](./0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md)). Where it does, any name that the package does not write may be one that it gives itself, the name of a module of it too.
[Bug 0933](./0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md) and [bug
0946](../0946-a-module-that-runs-code-over-a-dict-of-its-own-is-said-to-set-its-own-package.md) are the same reading, asked for `__package__`.

## Measured

Thirty of the causes that [bug 0979](./0979-a-circular-import-by-a-read-of-a-package-passes.md) adds, by lot: ten of salt, ten of prefect, ten of the other projects. For each, the statement of the package that makes the doubt was found by leaving out the others one
by one, and its outline run with Python 3.12 to 3.15. No package was run; vcrpy's was judged by reading.

| project                     | what makes the doubt                                                    | causes of the thirty | can the name be something else? |
| --------------------------- | ----------------------------------------------------------------------- | -------------------: | ------------------------------- |
| salt                        | `setattr(builtins, …)` in a function                                    |                   10 | no                              |
| prefect                     | a `__getattr__` that loads the module and sets it by `globals()`        |                   10 | no                              |
| sqlalchemy                  | `__go(locals())`                                                        |                    3 | no                              |
| pycord, `discord.utils`     | `from .http import *`, where `http` has `utils` by an import of its own |                    1 | no                              |
| disnake, `disnake.ui`       | `from .webhook import *`, whose `__all__` is built by `extend`          |                    1 | no                              |
| cherrypy                    | `setattr` on an object of its own, in a lambda                          |                    1 | no                              |
| vcrpy                       | `setattr(module, "__class__", …)`, asked for `__package__`              |                    1 | no                              |
| hug                         | `from falcon import *`, and falcon is not installed                     |                    1 | if falcon has the name          |
| pycord, `discord.ui.button` | `from .button import *`, whose `button` is a function                   |                    1 | yes                             |
| dask, `dask.array.random`   | another module of that name, where a setting says so                    |                    1 | yes                             |

Over the 314 projects of the corpus, the causes that give this reason, of all the causes of the rule:

|                                                                                    | every import           | `ignoring="deferred-imports"` |
| ---------------------------------------------------------------------------------- | ---------------------- | ----------------------------- |
| before [bug 0979](./0979-a-circular-import-by-a-read-of-a-package-passes.md) | 2,954 of 30,442, in 61 | 2,717 of 24,637, in 54        |
| with it                                                                            | 3,559 of 31,107, in 65 | 2,884 of 24,806, in 57        |

Sqlalchemy alone has 1,421 of the 3,559. How many of them all are not so is not measured: the thirty say what kinds there are, not how many of each.

## Where the read's own import is sure

Seven of the thirty, all of salt, are reads whose own file imports the module: `import salt.utils.args` in a module inside `salt.utils`, which then reads `salt.utils.args.split_input`. The statement loads
`salt.utils` and there is no doubt in it. The read asks `salt` for `utils`, which `salt` has only once `salt.utils` has run to its end, or if `salt` binds the name itself: the doubt is of that. 205 of the causes that [bug 0979](./0979-a-circular-import-by-a-read-of-a-package-passes.md) adds are of
this kind, 193 of them salt's. To take such a read for one of the module would not pass anything, but it would say a cycle where the package does bind the name, and what it says over the corpus is not measured. So they are left as they are,
and go with the doubt itself.

## Verification

- [x] dropped-on-purpose — what the ruling takes out is gone; the `__getattr__` arm is [bug 1005](../1005-a-package-with-a-getattr-is-said-to-bind-its-own-modules-otherwise.md) (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Red first: the four bodies above are found to be on the cycle, and not "not known".
- [x] dropped-on-purpose — what the ruling takes out is gone; the `__getattr__` arm is [bug 1005](../1005-a-package-with-a-getattr-is-said-to-bind-its-own-modules-otherwise.md) (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): A cause still: a package that sets a name on itself by `setattr(sys.modules[__name__], name, value)`, by `globals()[name] = value` where the value is no module of it, and by `exec` with no globals.
- [x] dropped-on-purpose — what the ruling takes out is gone; the `__getattr__` arm is [bug 1005](../1005-a-package-with-a-getattr-is-said-to-bind-its-own-modules-otherwise.md) (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): The count over the corpus, before and after.
