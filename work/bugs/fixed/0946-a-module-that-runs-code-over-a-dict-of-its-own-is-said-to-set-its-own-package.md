# Bug 0946: a module that runs code over a dict of its own is said to set its own `__package__`

## Status

- **State:** Fixed — 2026-12-26, out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25): the guess that a module which runs `exec` or `eval`, over a dict of its own or not, may set its own `__package__` is gone with [bug 0933](./0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md)'s, and the relative imports of such a module are read from the package its place gives it. Measured at the head of the pull request by its review: `from .other import X` beside `exec("y = 1", names)` is the finding where it was a cause. No exact reading of what `exec` is given was built: there is nothing left for it to decide.
- **Severity:** Low: a false red that no waiver applies to, but few modules have no other reason for it: 14 of the 544 modules it holds of, over 317 installed packages.
- **Origin:** self-found · the wide comparison of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), whose rule over attrs gave 14 causes where 1 was recorded
- **Reported:** 2026-12-23
- **Scope:** eess-py: every rule that reads a relative import. The same reading as [bug 0933](./0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md)'s, whose rules keep `exec` and `eval` a cause however they are called.

## Symptom

```python
from .other import X

names = {}
exec("y = 1", names)
```

"what `from .other import X` imports is not known: this module may set its own `__package__`". The code runs over `names`, and the module keeps its own package.

## Root cause

[Bug 0846](./0846-a-package-a-module-sets-through-its-globals-is-not-read.md) takes any module that `may_add_by` (`native/crates/eess-py-native/src/defined.rs`) holds of for one that
may set its own `__package__`. That asks only whether `exec` or `eval` is read, and not what it is given.

## What Python does

A module `p.m` runs `__package__ = 'q'`, then has `from .other import X`. Run with Python 3.12, 3.13, 3.14 and 3.15, which agree; the last column says whose `other` is loaded.

| the globals argument                                                                                                  | loads   |
| --------------------------------------------------------------------------------------------------------------------- | ------- |
| none, or `None`                                                                                                       | `q`'s   |
| `globals()`, `vars(module)`, `module.__dict__`, a frame's `f_globals`, `f.__globals__`                                | `q`'s   |
| `locals()` at the module's top                                                                                        | `q`'s   |
| `{}`, `dict()`, `{**globals()}`, `dict(globals())`, `globals().copy()`                                                | its own |
| a name bound to `{}`, also after `names.update(globals())`                                                            | its own |
| a parameter, called with `{}`                                                                                         | its own |
| a parameter, called with `globals()`; or with `None`, and the code says `global`                                      | `q`'s   |
| `{}`, and `globals()` for the locals                                                                                  | `q`'s   |
| `{}`, and the code sets `sys.modules['p.m'].__package__`, or its caller's frame's, or that of a function it is handed | `q`'s   |

The last row is no way of `exec` alone: any function that the module calls can do it, and a call is no cause.

## Measured

By a script over the sources, 2026-12-23: the modules that have a relative import and a way to give themselves names, and of those the ones with no other way than
`exec` or `eval` with a globals argument.

| what                                                    | such modules | by code run over a dict alone |
| ------------------------------------------------------- | ------------ | ----------------------------- |
| pydantic, Django, attrs, FastAPI, LangChain's core      | 31           | 0                             |
| the 317 packages installed beside them (20,371 modules) | 544          | 14                            |

attrs is not one of the 14: its `_make.py` runs `eval(bytecode, globs, locs)`, and it also has `setattr(cls, name, value)` and reads `sys.modules`, which is [bug 0933](./0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md).

## Two parts

- **Exact, 5 of the 14 modules (32 relative imports):** the argument is a dict display or `dict(…)`, or a name that its scope binds to nothing else, and the locals are not the module's.
  Such a dict is no module's. Nothing passes that Python would read otherwise, but for the last row of the table.
- **With a gap, the other 9 (43 relative imports):** a parameter, an attribute or another name. What it holds is not known. Read as another dict, a caller that hands it `globals()` is missed only where
  that caller is in another module, and one that hands it `None` is missed anywhere.

## Decision

Of 2026-12-23, by the coordinator of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md):

- **The exact part is not built yet.** It was begun on the branch of [bug 0933](./0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md), whose narrowing of the same reading was taken out after its
  reviews. Whether it can stand without that is asked after tasks 58 and 117.
- **The part with a gap is not built.** It would open a way to a false green, to spare 9 modules of 20,371 a cause. Such a module stays a cause, and is told to import by the module's full name.

## Verification

- [x] dropped-on-purpose — the guess is gone, and with it the exact reading (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Red test written first: the module above is judged; each row of the table that loads `q`'s stays a cause
- [x] dropped-on-purpose — the guess is gone, and with it the exact reading (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): `ran_as_found` (Python's run of the imports) over the same forms
- [x] dropped-on-purpose — the guess is gone, and with it the exact reading (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): The causes of the five projects counted again
