# Bug 0882: a `*` takes a package's own modules as if their imports always ran and always found them

## Status

- **State:** Draft
- **Severity:** Low — two false greens and two false reds, and none met in real code. In the 45,799 modules on disk for the comparison over
  real packages (327 projects), the `__init__` of a package imports its own modules 21,628 times, 263 of them under an `if`, a `try` or a
  `with`, and 1,956 under `TYPE_CHECKING`. 50 `*` imports are of such a package that has no `__all__`, and none of those packages has one of
  these 2,219 imports. With a literal `__all__` the `*` is read from that, and the defect is not reached.
- **Origin:** self-found · building the fix of [bug 0854](./fixed/0854-a-name-a-star-gives-only-where-a-package-s-own-module-is-there-is-read-as-given.md), 2026-12-22
- **Reported:** 2026-12-22

## Symptom

`facade.py` is `from pkg import *` in each, and Python is 3.12 to 3.15, which agree.

**1. The module is elsewhere on the package's path: a false green.**

```python
# pkg/__init__.py                 (parts/plugin.py is beside pkg; pkg/plugin.py is not there)
import os
__path__.append(os.path.join(os.path.dirname(__file__), "..", "parts"))
from . import plugin
```

`notImport(files("src/parts/**"))` over `facade.py` passes. Python's `*` takes `pkg.plugin`, which is `parts/plugin.py`. The package's own
import is a finding, by "sets, or may set, its own `__path__`", where the rule is asked of it.

**2. The import did not run: a false green for what takes the name.**

```python
# pkg/__init__.py                 (pkg/plugin.py is there)
from typing import TYPE_CHECKING
if TYPE_CHECKING:
    from . import plugin

# app.py
from facade import plugin
```

`onlyImport(files("src/facade.py"))` over `app.py` passes. Python raises `ImportError: cannot import name 'plugin' from 'facade'`. The same with
`if not __name__:` over the import, and with `del plugin` after it. `from pkg import plugin` is right: Python then imports the module.

**3. The same, asked of the `*` itself: a false red.**

```python
# pkg/__init__.py
if not __name__:
    from . import plugin
```

`notImport(files("src/pkg/plugin.py"))` over `facade.py` is a violation, "`from pkg import *` imports `pkg.plugin`". Python never loads it. Under
`TYPE_CHECKING` it is right, and passes.

The engine and the evaluator agree on each, so their comparison is silent. Python's own run of the imports stops the evaluator on 1 and 3, and on
the `del` of 2, but not on the form of 2 above.

**4. A plain module that gives itself a `__path__`: a false red.**

```python
# m.py                            (parts/x.py is beside it)
import os
__path__ = [os.path.join(os.path.dirname(__file__), "parts")]
import m.x as x

# take.py
from m import x
```

Python 3.12 and 3.15 give `take.py` the module. A rule over it says "`m` is `m.py`, which binds no `x` that can be read". Before the fix of
[bug 0854](./fixed/0854-a-name-a-star-gives-only-where-a-package-s-own-module-is-there-is-read-as-given.md) it passed, and said nothing of `parts/x.py`. A module that is no package is not asked
whether it sets its path, where a package is.

## Root cause

What a `*` takes of a package with no `__all__` is asked in two places of `native/crates/eess-py-native/src/bindings.rs`, and of the
evaluator alike:

- `imported_of_its_own` lists the modules the `__init__` imports of its own for certain: it leaves out what a function or
  `TYPE_CHECKING` holds, but asks nothing of an `if`, a `try` or a `del`; and it leaves out, with no word, a module that is declined.
- `as_starred` takes a name that only such an import binds as bound where the module is found. It does not ask whether the import ran, which
  `binds_on_some_ways` answers for every other binding
  ([bug 0840](./fixed/0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)).

## What a fix would do

Not known, for 1 and 3: the module goes among those the `*` may take, with the reason the other unread cases have. For 2, `binds_on_some_ways` asked of
`Binds::Itself` too. Another module may have loaded `pkg.plugin` by then, which binds it in `pkg`, so the answer is not "nothing". The comparison over real packages
shows what it costs: by the counts above, nothing.
