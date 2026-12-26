# Bug 0948: a module that gives itself names by `globals()` beside a `*` import is not seen to

## Status

- **State:** Rejected — 2026-12-25, out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25): `globals()["__package__"] = …` changes the module as it runs, and eess-py judges the source as it is written. The relative imports of such a module are read from the package its place gives it, and nothing is said. `docs/python.md` ("What eess-py judges") names the form.
- **Severity:** High by the board's scale, for it is a false green, and written out: the module's own `__package__` is set, and its relative imports are read as if it were not. But no module of the 314 projects of
  the reviews that has a `*` import beside one of the builtins below spells `__package__`.
- **Origin:** self-found · building [bug 0933](../fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md)
- **Reported:** 2026-12-23

## Symptom

```python
from lib.names import *

globals()["__package__"] = "other"
from .util import WHO  # Python takes `other.util`; eess-py reads `pkg.util`, and a rule that allows only that passes
```

The same with `globals().update(…)`, `vars()[…] = …` and `exec(…)`, wherever the `*` import stands in the module and whatever it is from: a module of the project, the standard
library, or nothing that is found. `sys.modules[…]` and `sys._getframe()` are seen, and so is `__package__ = "other"`. Python 3.13 was run on each.

`inspect.stack()[0].frame.f_globals[…] = …` is seen neither beside a `*` nor without one.

An import _of_ a name that such a module gives itself is a cause where it should be none, and its words are wrong: "`pkg.m` is `pkg/m.py`, which binds no `x` that can be read". Without
the `*`, `not_import` reads it as an import of `pkg.m`, whatever `x` is, and `only_import` says that "whether `pkg.m` binds `x` is not read".

## Root cause

A name that a module with a `*` import does not bind is not resolved (`Declined::StarImport`, `native/crates/eess-py-native/src/scopes/names.rs`), for the `*` may bind it.
`may_add_by` (`native/crates/eess-py-native/src/defined.rs`) asks which references are `globals`, `vars`, `exec` and the like by what they are resolved to, so it hears nothing of these.
For what a module _may_ do, a name that is one of the builtins unless the `*` binds another is enough.

`inspect.stack` is not on `may_add_by`'s list.

## Measured

By Python's parse of the 314 projects: 82 modules in 32 projects have a `*` import beside a use of `globals`, `locals`, `vars`, `exec`, `eval`, `setattr` or `__import__`; 43 of them have a
relative import, and three of those are in doubt today for another reason. That leaves **40 modules in 15 projects** that a fix would put in doubt. `setattr` is in 19 of them, `globals` in ten: settings of Django that write
`globals()`, scripts that call `eval`, models that set attributes on objects, and httpx's `__init__`.

`inspect.stack()`, its frame's names taken: 10 modules in 8 projects, 3 of them with a relative import. That one is [bug 0972](./0972-a-module-that-sets-its-own-package-by-an-attribute-is-read-as-known.md)'s now.

## What is left of it

The false green is real on eess-py as it is, and the fix is small: a name that the `*` may leave a builtin counts as that builtin in `may_add_by`. What has changed is its price. It was to be built on a rule of [bug 0933](../fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md) that
knew a harmless place from another, and then 16 modules would have become a cause. That rule is out. As it is, every `setattr` and every `globals()` is a cause, so the fix would put all 40 in doubt, none of which was seen to set
its package, and each of httpx's `*` imports in its `__init__` would be a finding that no waiver applies to. So it waits: with a declaration by the rule's author, as [bug 0933](../fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md) proposes next, the 40 can be declared, and then it can be built. If the declaration does not
come, the choice is between this false green and those 40.

## Verification

- [x] dropped-on-purpose — code that changes itself as it runs is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Red test written first: `globals()["__package__"]` beside a `*` import, a cause
