# Bug 0853: a module handed on as a value gains a name that eess-py does not see

## Status

- **State:** Draft
- **Severity:** Low. Measured: a false green, as [bug 0850](./fixed/0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md)'s, in the ways of setting a name on a module that its fix does not read, and one false red. Each is rare in code people write.
- **Origin:** self-found · deciding the shapes of [bug 0850](./fixed/0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md), and the review of its fix, 2026-12-22
- **Reported:** 2026-12-22

## Symptom

`from pkg import util`, where `pkg` has a module `util` and other code of the project sets `util` on it first. Python gives that value and
never loads the module; a rule that allows only `pkg/util.py` passes. Every row is measured: CPython 3.13 gives the value, and the engine
is **green**.

| what sets it                                                                                                                                                                                       | why it is not seen                                         |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------- |
| `def go(m): m.util = 1`, then `go(pkg)`; `for m in [pkg]: m.util = 1`; `with nullcontext(pkg) as m: m.util = 1`                                                                                    | a value no name says                                       |
| `(pkg if c else None).util = 1`, and `m = pkg if c else None` or `m = None or pkg`, then `m.util = 1`                                                                                              | the same                                                   |
| `K.mod.util = 1` and `self.mod.util = 1`, `mod` a class's or an object's name for `pkg`                                                                                                            | the same                                                   |
| `sys.modules["pkg"].util = 1`, `import_module("pkg").util = 1`, `__import__("pkg").util = 1`                                                                                                       | what an item or a call gives                               |
| `d = pkg.__dict__` or `d = vars(pkg)`, then `d["util"] = 1`; in `pkg`: `g = f.__globals__`, then `g["util"] = 1`                                                                                   | the dictionary is handed on                                |
| `pkg.__setattr__("util", 1)`, `object.__setattr__(pkg, "util", 1)`, `pkg.__dict__.__setitem__("util", 1)`                                                                                          | no form the fact reads                                     |
| `put = setattr`, then `put(pkg, "util", 1)`                                                                                                                                                        | the builtin by an assigned name; one by an import is read  |
| `mock.patch.object(pkg, "util", 1, create=True).start()`, `mock.patch("pkg.util", …)`                                                                                                              | a library sets it                                          |
| `pkg.__getattr__ = …`, and `pkg.__class__ = …` a class with a property `util`                                                                                                                      | another name than the one that is taken                    |
| in a helper the package calls: `sys._getframe(1).f_globals["util"] = 1`, `inspect.stack()[1].frame.f_globals["util"] = 1`; in a decorator it uses, or of its function: `f.__globals__["util"] = 1` | the globals are read as those of the module that writes it |
| in `pkg`: `getattr(f, "__globals__")["util"] = 1`                                                                                                                                                  | an attribute by a text                                     |
| any of the forms that are read, in a file whose facts are not read (one in Latin-1) or that the project leaves out (`ignore`)                                                                      | the file is passed over, and nothing says so               |

Every file of the project counts, whether it lies under a root or not: a test folder beside `src` is read. Not measured, and not read: what
an installed package sets on a module of the project's.

One more is a false red, measured. `pkg/__init__.py` has `from .app import app`, other code says `app.config = {}` of that `app`, and
`pkg/app/config.py` exists. `from pkg.app import config` gives the module, and the rule that allows only that file is red: the walk takes
`pkg.app` for the module `pkg/app`, which the object hides. It is a known layout of Flask and FastAPI projects, and none of the 327 projects
of the wide comparison has it.

And two limits of what is read elsewhere:

- `notCall` and `notRead` read `util` of `from pkg import util` as the submodule, for the names walk does not ask what is set on a module.
- `import pkg.util as util`, the remedy the finding names, always loads the module, so the file depends on it as it says. Where the module had
  been loaded before the name was set, Python binds the value all the same (measured on the four versions).

pytest's `monkeypatch.setattr(pkg, "util", …)` is left out on purpose, not missed: it undoes itself after each test ([bug 0850](./fixed/0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md)).

## Root cause

A parameter's value, a loop's and a call's are values that no name says, as `self` is. Read as "may be the module", each `self.config = …`
of a project would make every `from pkg import config` not known. So they are read as no module.

## Fix

Not designed. A parameter could be read by the arguments its function is called with where every call is in view; that is a reading of its
own, and the first question is whether any project of the wide comparison has the shape. A file that is not read could be said once, as
`called_by` says whether every file was.

## Verification

- [ ] Red test written first, by Python: each row above, as a case
