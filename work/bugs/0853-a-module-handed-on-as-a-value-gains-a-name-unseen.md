# Bug 0853: a module handed on as a value gains a name that eess-py does not see

## Status

- **State:** Draft
- **Severity:** Medium. Measured: a false green, in forms people write: `pkg.util = make()`, `pkg.util = Util()`, and a registry that sets
  computed names. It is the half of [bug 0850](./fixed/0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md)'s
  symptom that its fix leaves out by decision, because what is set on it, the name, or what it is given is not certain there.
- **What settles it:** whether what the name is given can be the module itself (`importlib.reload(pkg.util)` is, `make()` may be, `Util()` of a
  class is not), and, of a computed name, whether it can be that name. Read without that, two of 314 real projects got 670 findings that
  were wrong or not wanted, and lost 118 real cycles; so a fix answers it first, and is measured over them.
- **Origin:** self-found · deciding the shapes of [bug 0850](./fixed/0850-a-package-s-own-name-set-by-its-globals-or-an-importer-is-read-as-its-submodule.md), and the two reviews of its fix, 2026-12-22
- **Reported:** 2026-12-22

## Symptom

`from pkg import util`, where `pkg` has a module `util` and other code of the project sets `util` on it first. Python gives that value and
never loads the module; a rule that allows only `pkg/util.py` passes. Every row is measured: CPython 3.13 gives the value, and the engine
is **green**.

| what sets it                                                                                                                                                                                                                                                   | why it is not seen                                                            |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| `setattr(pkg, name, 1)`, `setattr(pkg, cls.obj_name(), cls)`, `pkg.__dict__[name] = 1`, `vars(pkg).setdefault(name, 1)`, `f.__globals__[name] = 1`; `NAME = "util"`, then `setattr(pkg, NAME, 1)`; `setattr(pkg, "ut" + "il", 1)`; `setattr(pkg, f"ut{k}", 1)` | the name is not written out: [the registry](#a-registry), below               |
| `pkg.__dict__.update(d)`, `.update(dict(util=1))`, `.update([("util", 1)])`, `.update(**{"util": 1})`; `setattr(pkg, *["util", 1])`                                                                                                                            | the same                                                                      |
| `pkg.util = make()`, `pkg.util = Util()`, `pkg.util = other`, by an attribute, `setattr`, `setdefault`, `update` or an item; `for pkg.util in [1]`, `with nullcontext(1) as pkg.util`, `pkg.util, y = 1, 2`                                                    | what it is given may be the submodule: [what is given](#what-is-given), below |
| `me = pkg` on one way and an object on another, or under one order of the roots alone, then `me.util = 1`                                                                                                                                                      | what it is set on may be another thing                                        |
| `import app.core`, then `app.core.db = 1`, where another root holds an `app` with no `core`; the importing file is in both roots, so one order alone loads it                                                                                                  | under one order what it is set on is no module                                |
| in `pkg`: `f.__globals__["util"] = 1` where `f` is decorated or a method, and `(lambda: 0).__globals__["util"] = 1`; elsewhere: `pkg.f.__globals__["util"] = 1`, or by `from pkg import f`                                                                     | whose globals they are is not certain, or not asked                           |
| `pkgutil.resolve_name("pkg").util = 1`, `operator.setitem(pkg.__dict__, "util", 1)`                                                                                                                                                                            | what a call gives, or does                                                    |
| `def go(m): m.util = 1`, then `go(pkg)`; `for m in [pkg]: m.util = 1`; `with nullcontext(pkg) as m: m.util = 1`                                                                                                                                                | a value no name says                                                          |
| `(pkg if c else None).util = 1`, and `m = pkg if c else None` or `m = None or pkg`, then `m.util = 1`                                                                                                                                                          | the same                                                                      |
| `K.mod.util = 1` and `self.mod.util = 1`, `mod` a class's or an object's name for `pkg`                                                                                                                                                                        | the same                                                                      |
| `sys.modules["pkg"].util = 1`, `import_module("pkg").util = 1`, `__import__("pkg").util = 1`                                                                                                                                                                   | what an item or a call gives                                                  |
| `d = pkg.__dict__` or `d = vars(pkg)`, then `d["util"] = 1`; in `pkg`: `g = f.__globals__`, then `g["util"] = 1`                                                                                                                                               | the dictionary is handed on                                                   |
| `pkg.__setattr__("util", 1)`, `object.__setattr__(pkg, "util", 1)`, `pkg.__dict__.__setitem__("util", 1)`                                                                                                                                                      | no form the fact reads                                                        |
| `put = setattr`, then `put(pkg, "util", 1)`                                                                                                                                                                                                                    | the builtin by an assigned name; one by an import is read                     |
| `mock.patch.object(pkg, "util", 1, create=True).start()`, `mock.patch("pkg.util", …)`                                                                                                                                                                          | a library sets it                                                             |
| `pkg.__getattr__ = …`, and `pkg.__class__ = …` a class with a property `util`                                                                                                                                                                                  | another name than the one that is taken                                       |
| in a helper the package calls: `sys._getframe(1).f_globals["util"] = 1`, `inspect.stack()[1].frame.f_globals["util"] = 1`; in a decorator it uses: `f.__globals__["util"] = 1`                                                                                 | whose globals they are is not read                                            |
| in `pkg`: `getattr(f, "__globals__")["util"] = 1`                                                                                                                                                                                                              | an attribute by a text                                                        |
| any of the forms that are read, in a file whose facts are not read (one in Latin-1) or that the project leaves out (`ignore`)                                                                                                                                  | the file is passed over, and nothing says so                                  |

Not measured, and not read: what an installed package sets on a module of the project's.

### A registry

nova 34.1.0 sets each of its classes on their package as it is defined (`nova/objects/base.py`), and the project imports from that package
431 times:

```python
class NovaObjectRegistry(ovoo_base.VersionedObjectRegistry):
    def registration_hook(self, cls, index):
        ...
        if not hasattr(objects, cls.obj_name()):
            setattr(objects, cls.obj_name(), cls)
```

`from nova.objects import instance` takes the module `nova/objects/instance.py`, which is right, for each class is called `Instance` and no
module is. Read as "any name", the line made each of those imports not known. Whether a name that is computed can be `util` is what would
settle it: the names a registry's call can give (here those of the classes it decorates), a name that a list or a constant of the module
gives, and one that is written in part (`f"handler_{n}"`, which cannot be `util`).

### What is given

twisted 26.10.0 installs its reactor by setting it on the package (`twisted/internet/main.py`), and imports it from there in 304 places:

```python
def installReactor(reactor):
    ...
    twisted.internet.reactor = reactor
    sys.modules["twisted.internet.reactor"] = reactor
```

The first `from twisted.internet import reactor` of a process loads `reactor.py`, which installs one, and binds what that is. Where another was
installed before, Python binds that and never loads `reactor.py` (a copy of the form, run on the four versions). Read as set, the line took 118
real cycles through `reactor.py` with it, and told of each of the 304. dask 2026.11.0 writes `dask.config = importlib.reload(dask.config)`,
which gives the package the module it has. What would settle it: what a call gives where it is a class of the project, or Python's own by its
name, and what a parameter is given where every call is in view.

The random comparison runs every import by Python, and is red on the last of the table's forms by an order of the roots, whatever the rule says (seed 104900957,
80 projects of 6 rules, project 5: "Python binds no submodule, and it is read as one alone"). Where the importing file is in one root, the rule itself is a finding, "by which root
comes first".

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
