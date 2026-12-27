# Bug 0972: a module that sets its own `__package__` by an attribute is read as known

## Status

- **State:** Rejected — 2026-12-25, out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25): `sys.modules[__name__].__package__ = …` changes the module as it runs, and eess-py judges the source as it is written.
- **Severity:** High by the board's scale, for it is a false green: a relative import is read from the wrong package, and a rule that allows it passes. Not met in real code: 314 public
  projects set a `__package__` attribute in eleven places, each on a module just made or on an object, and none on the module itself. Six of their files read their own import of themselves, and none
  writes by it.
- **Origin:** self-found · the review of [bug 0933](../fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md)'s first fix, and asking Python what the sabotage rows of its second guard, 2026-12-23. No fix of that bug is in, and this
  does not turn on it.
- **Reported:** 2026-12-23

## Symptom

```python
# src/app/m.py
import os
os.sys.modules[__name__].__package__ = "other"
from .util import WHO          # `other.util` on Python 3.12, 3.13, 3.14 and 3.15
```

`onlyImport(files("src/app/util.py"))` passes. The same holds of each line below, alone in the module but for its imports. All four versions take `other`, and eess-py says nothing.
`NAME` is `"__pack" + "age__"`, `me` is `os.sys.modules[__name__]` or the module's own import of itself, and `helpers.itself(name)` gives `sys.modules[name]`.

| how it is written                             | the forms                                                                                                                                                                                                                    |
| --------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| the attribute is set, or deleted              | `me.__package__ = "other"`; `+=`; with an annotation; as the target of a `for`, a `with`, a tuple or a comprehension; `(it := me).__package__ = …`; `del me.__package__` or `None`, with `__spec__` and `__name__` set       |
| the module is had another way                 | `importlib.util.sys.modules[__name__]`, `helpers.itself(__name__)`, `pkgutil.resolve_name(__name__)`, `inspect.getmodule(f)`, `from . import m`                                                                              |
| its type writes to it                         | `me.__init__("other.x")`, `me.__setattr__(NAME, "other")`, `types.ModuleType.__init__(me, "other.x")`; `super(types.ModuleType, me).__setattr__(…)`; `type(os).__setattr__`                                                  |
| its dictionary is written to                  | `me.__dict__` by `update` or `\|=`, `me.__getstate__()`; a function's `__globals__`; the `f_globals` of a generator's frame, a traceback's, `os.sys._getframe()`'s and `inspect.stack()[0].frame`'s                          |
| the attribute is named as a text              | `operator.attrgetter("__dict__")(me)`, `operator.methodcaller("__setattr__", NAME, "other")(me)`, `pkgutil.resolve_name("app.m:__dict__")`, `getattr(me, name)` where `name` is a variable, an f-string or a decoded `bytes` |
| in a `match`, or by a `from` import           | `case object(__dict__=names)`, `case object(__setattr__=put)`, a class whose `__match_args__` names it; `from app.m import __dict__`, `__init__` or `__setattr__`, absolute or relative                                      |
| no attribute of the module is named           | `inspect.getmembers(f)`, `gc.get_referents(me)`                                                                                                                                                                              |
| a builtin, by another module's name           | `codecs.builtins.exec(NAME + " = 'other'")`; `eval`, `globals`, `locals`, `vars`, `setattr` and `getattr` the same                                                                                                           |
| other code is put in a function of the module | `f.__code__ = compile(NAME + " = 'other'", "x", "exec")`, then `f()`                                                                                                                                                         |

An identifier that Python folds to one of these is one of them: `me.__ｐackage__`, with a wide letter.

## Root cause

Whether a module may set its own package is asked only of one that has a way to give itself names: `may_add` (`native/crates/eess-py-native/src/defined.rs`) looks for eleven names (`globals`,
`setattr`, `sys.modules` and so on) and for `enum`'s `_convert_`. None of the lines above says one as eess-py resolves it.

## What a fix would do

Not the rule that [bug 0933](../fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md) tried. The table is what was thought of in one day, and each hour of asking Python made it longer. That rule's last form of this, names with two underscores in
doubt unless they are known to be harmless, would put 257 of 2,357 modules in doubt that are known today: drawn by lot from those of the 314 projects with a relative import.

The first row can be asked for alone. An assignment to an attribute `__package__`, or a `del` of one, is a cause where it stands in a module that has a relative import, unless what it is set on is known to be
another. Eleven places in the 314 projects would be asked about.

## Verification

- [x] Each form run by Python 3.12 to 3.15, and asked of eess-py as it is, alone in its module.
- [x] dropped-on-purpose — code that changes itself as it runs is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Red test written first: the first row, a cause
