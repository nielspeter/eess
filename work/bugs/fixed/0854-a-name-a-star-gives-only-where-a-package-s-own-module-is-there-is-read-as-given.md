# Bug 0854: a name a `*` gives only where a package's own module is there is read as given

## Status

- **State:** Fixed — 2026-12-22, on the branch `eess-py-bug-0854`: what a `*` gives by a package's import of its own module is not known where that module may not be there, and nothing where it is not, on both sides.
- **Severity:** Medium — a false green, of the class of [bug 0842](./0842-an-import-of-what-a-found-module-lacks-is-read-as-binding.md): `onlyImport` passes an import on which Python raises `ImportError`. It takes a package that
  sets its own `__path__`, or that imports a module of its own that is not there by its full name, and a `*` over that package. None of
  the 45,799 modules on disk for the comparison over real packages has the shape. It also reddens a CI run whose random step draws seed
  104900957 (project 6 of the rules step).
- **Origin:** self-found · CI's random step on pull request #412, 2026-12-22
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-22

## Symptom

```python
# pkg/__init__.py
import contextlib
from pkgutil import extend_path
__path__ = extend_path(__path__, __name__)
with contextlib.suppress(ImportError):
    from . import plugin      # a part of the package that another distribution may install

# facade.py
from pkg import *

# app.py
from facade import plugin
```

Where nothing has installed `pkg/plugin.py`, Python 3.12 to 3.15 raise `ImportError: cannot import name 'plugin' from 'facade'`.
`onlyImport(files("src/facade.py"))` over `app.py` passed. The same import made of `pkg` itself was a finding.

**The project of the seed** has `__path__.append('x')`, `from . import core`, `if not core:` and `core = 1` in `lib/core/__init__.py`, a
`*` over it in `lib/db.py`, and `from lib.db import core`. The engine passed it and the evaluator said it is not known. Python raises, but
because `lib.core` cannot be loaded at all: where it loads, `core` is bound whichever way its statements ran. So the engine's answer
stands there, by what [bug 0851](./0851-a-name-a-module-imports-from-itself-as-it-runs-is-read-as-bound.md) says of whoever imports from a module that does not load, and the evaluator was more careful than it need
be. Without the `if`, or with a `suppress` around the import, the same difference is the engine's false green.

What each said before, of a `*` over a package that sets its path and does not hold the module:

| the package's `__init__`                                     | Python           | engine    | evaluator                  |
| ------------------------------------------------------------ | ---------------- | --------- | -------------------------- |
| `from . import util`, under a `suppress`, a `try` or an `if` | raises           | **green** | finding, "binds no `util`" |
| the same, the module in another folder of the path           | binds            | green     | finding, "binds no `util`" |
| `from . import util`, and nothing else                       | raises           | **green** | finding, "binds no `util`" |
| `import pkg.util as util`, under a `suppress`                | raises           | **green** | **green**                  |
| the same, in a package that does not set its path            | raises           | **green** | **green**                  |
| `from . import util` under a `suppress`, and `__all__`       | raises           | finding   | **green**                  |
| the seed's, with `if not util: util = 1`                     | raises, or binds | green     | finding, "not read"        |

## Root cause

A package whose only binding of a name is an import of its own module of that name is read apart (`Binds::Itself`), for an import of the name
from the package takes the module, whose own reading says whether it is there. A `*` import has no such second reading, and
`as_starred` (`native/crates/eess-py-native/src/bindings.rs`) took `Itself` for bound. It never asked whether the module is found. `import pkg.util as util` was `Itself` too where no finder finds
`pkg.util`, and a plain module that imports itself so (`import m.x as x`) passed without a `*`.

The evaluator read the first form as an import of a name the package lacks, and so of a name the module takes from itself, which is what
`from . import x` is where no folder can hold `x`. A path the package sets was not asked about.

## Fix

- **What a `*` gives** (`as_starred`; the evaluator's `star_binds`): not known where the module is declined, for its package's path may hold it
  or not. The names walk is told what it was: it asks what the name is where the import has run, and that is the module.
- **`import m.x as x` where no finder finds `m.x`** (`by_its_imports`; the evaluator's `bound`) raises, and binds nothing. For the names walk it
  still says what the name is.
- **The evaluator** asks whether the package's path may hold the module (`takes_a_declined`) before it reads the import as one of the
  package from itself. That settles the seed's project and the `__all__` one.

- **A module that is no package** has nothing under it, whatever finder the environment has (`is_of_a_plain_module`; the evaluator's `why_declined`): Python looks for its
  `__path__` first and asks no finder where there is none. Read otherwise, `import m.x as x` was fixed in a bare environment alone, and still passed beside an editable
  install's finder. One that gives itself a `__path__` is asked for.

No answer moves to a pass that Python contradicts. Most move from a pass to a finding. Two kinds move the other way. Where the package that has the `*` holds a module of
the name itself, the import was not known, for the `*` was read to give the name; it gives nothing, and Python takes that module. And beside another finder, an import of a name that a plain module outside
the project lacks was not known to a rule that names a module (`modulesNamed`), for the finder might serve it; it is read now as it is where no other finder is, and passes. The import raises, and Python asks
that finder nothing. The verdict of a rule in `workspace` that said otherwise is turned. A package that cannot be loaded at all
still gives its importers no finding of their own.

## Verification

- [x] Red first, by Python 3.12 to 3.15, which agree on each: "what a star gives of a package whose own module of the name may not be there,
      their files allowed", in `cycles`, over `known/src/absent` and `known/src/takes_absent`. Of its 10 findings the engine before had
      one (`listed`), and the evaluator before stopped on Python's run. `set_if_not` is the seed's package, green on both; `not_caught` is the same with one statement
      less, and `suppressed` with a `suppress`, both red.
- [x] "a call through a star of a package whose own module of the name may not be there, or is not": the names walk's answer, a violation as before.
- [x] "the same where the package that has the star holds a module of the name, that module alone allowed": a finding before, green now, and Python takes the module on 3.12 to 3.15.
- [x] "a plain module that imports a module of its own, beside another finder": the taker passed before. Python was run with a finder that writes down what it is asked: never for the module of
      a plain one, and for that of one with a `__path__`.
- [x] "a name that is not in what is found, under a root beside the project and beside another finder", in `workspace`: turned from red to green, by Python with a finder that writes down what it is asked.
- [x] Eight sabotage rows, "binds: …" and "absent: …", each red.
- [x] The random generator makes such a package in one of twenty, what a `*` takes of it, and what takes the name of that (`ABSENT`). Seeds 8541, 8542, 8544 and 5401, 80 projects each: none differs.
- [x] One import rule over the 327 packages of the wide comparison (27,055 modules), by the engine before and after: 34,899 findings, none new and none gone.

Found beside it, and not of this question: what the `*` itself imports of such a package, and a package's own module imported only under a
condition → [bug 0882](../0882-a-star-takes-a-package-s-own-modules-as-if-their-imports-always-ran-and-found-them.md)
