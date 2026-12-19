# Bug 0842: an import of what a found module lacks is read as binding

## Status

- **State:** Fixed — 2026-12-19, on the branch `eess-py-bindings`: what an import takes of a found module is asked one step, in the engine and the evaluator: nothing where the module lacks the name, not known where it may give it.
- **Severity:** High — a false green, of the class of
  [bug 0791](./0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md): a package binds a name only by
  an import that raises, and `from pkg import name` is read as taking that binding. That record left the found module out of its scope;
  no record held it.
- **Origin:** self-found · the re-check of the later commits of pull request #395, 2026-12-19
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-19

## Symptom

Each `__init__` is a package `pX` of a root `known/src`, imported as `from pX import util` by `known/src/takes_pX.py`, under
`onlyImport(files("src/pX/__init__.py"))`:

```python
# f_lacks_found/__init__.py   (provider.py defines util, and no missing)
try:
    from provider import missing as util
except ImportError:
    pass
```

```python
# e_lacks_declined/__init__.py   (widened calls extend_path: widened.util is declined)
try:
    from widened import util
except ImportError:
    pass
```

```python
# m_stdpkg/__init__.py   (xml.nothere is read as the standard library's by its name)
try:
    from xml.nothere import util
except ImportError:
    pass
```

Python 3.13 and 3.15 raise `ImportError` on each `from pX import util`. The engine and the evaluator are green on each, and agree;
Python's own run of the import (`ran_as_found`) stops the evaluator on each.

## Reproduction

The fixture above, in a set in the form of `native/conformance/cases/py-rules/cycles`, recorded with
`python3 -I native/conformance/record/py/rules.py <set> python3.13`.

## Root cause

`Modules::by_its_imports` (`native/crates/eess-py-native/src/bindings.rs`) reads an import as binding
the name for certain unless the module it is written from is found by no finder or is declined; here that module is found (`provider`,
`widened`) or read as the standard library's (`xml.nothere`, `Found::Stdlib`), and the name it takes is what it lacks (`missing`), a
submodule that is declined (`widened.util`), or a module the standard library does not have. [Bug 0791](./0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)'s own principle (a module that
may not be found binds the name or raises, which is not known) applies to the declined submodule; the other two raise for certain.

## Fix

Since [bug 0840](./0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md), the three shapes
of the symptom, each under a `try` whose handler binds nothing, are not known already: a cause, in the words "whether `pX` binds `util`
is not read". What 0840 cannot see is a statement that runs on every way and binds nothing, the real form of which is
`with contextlib.suppress(ImportError):` over such an import: the package loads, and the name is not there. The cases are in that form.

**`what_from_takes`** (`native/crates/eess-py-native/src/bindings.rs`, and the evaluator's of the same name): what `from m import x`
takes of a found `m`, one step, never following `m`'s own imports (the family's walks keep a chain of them off the stack, and this asks
none):

- `m`'s module `x` found: bound (it is the module); declined, a package over it setting its own path: not known.
- `m` binds `x` by its own statements, or `m`'s source is not read: bound, as before.
- `m` may give any name, a `*` import or a `__getattr__`: not known.
- `m` lacks it, or `m` is a namespace package: nothing, the import raises.
- `m` the standard library's by its name and dotted, not one Python puts there itself: nothing where its package's folder is read (it
  holds no such module), else not known, as `find_named` reads a rule's name.

Asked only for what an import takes (`taking`, from `Modules::binds_taken` through `binds_past`, `start` and `by_its_imports`; the
evaluator's `bound(…, taking=True)`), never by the names walk: asked there, it changed a verdict written by hand of the set `calls`.

What each consumer does where it had `Yes`: `named_from` with a submodule of the name takes the submodule where the package's binding
is nothing (`Takes::Submodule`) and either where not known; without one, nothing is `lacks`, a cause, "binds no `util`", and not known a
perhaps, a cause; the arm of a module that is no package alike ([bug 0841](./0841-a-plain-module-s-name-not-known-passes-where-one-not-bound-is-red.md)).
A package that sets its own path and binds the name itself is now not known where Python binds it, on both sides: a loss of
precision, not a pass.

The random generator makes each shape: `INITS` (`native/conformance/record/py/random_rules.py`) holds an `__init__` that binds `{m}`
only under `contextlib.suppress(ImportError)`, by an import of what `{t}` lacks, of `{t}`'s module of the name, or of `xml.nothere`.
With this record's reading taken out of the evaluator, Python's run of the imports stops it on seed 8424 project 74 and seed 8427
projects 12 and 59; on the fix 8424/74 and 8427/59 differ in nothing.

## The re-check of pull request #401

The review of the branch found that this record's one-step reading opened a false green. "A found module lacks the name" was read as
certain, so the package bound nothing and `named_from` took the submodule alone. But a module can give itself a name that nothing in
it writes, and its facts' symbol table does not list that name. Probe `u_dyn`, now the case "a name a package binds by an import of
what a module gives itself by its globals, its submodule alone allowed": `dynmod.py` is `globals()['util'] = 1`. Python 3.13 takes the
package's binding and never loads `u_dyn/util.py`. The base was red, and this branch was green.

**Fix.** What a found module lacks is not known (`Binds::Unknown`, a cause) where it may give itself names. That is the reading
`defined.rs`'s `may_add` already gave a rule's target, and the evaluator's `SAYS` mirrors it. `may_add` is now shared, and
`what_from_takes` asks it on both sides. Every form it treats so, from Python's data model, where a module's names are its `__dict__`;
Python 3.13 binds the name through each one (`from m import util` after it):

- the dictionary itself: `globals()` (`globals()['util'] = 1`, `globals().update(…)`), and `locals()` and `vars()` at the module's top;
- code it runs: `exec`, `eval` (`eval('(util := 1)')`);
- a frame's globals: `sys._getframe`, `inspect.currentframe`;
- the module object, which `setattr`, its `__dict__`, a new `__class__` or another object put in its place then change, as `sys.modules`
  (`sys.modules[__name__]`), `importlib.import_module` and `__import__` give it. New here: `eval`, the two frame forms,
  `importlib.import_module` and `__import__`;
- the module importing itself by its name (`import m` in `m`, then `m.util = 1`), asked in `what_from_takes`, which knows the name;
- `enum`'s `_convert_`, as before.

A `*` import and a module `__getattr__` were read as not known already. What each consumer does: `named_from` with a submodule of the
name takes either, not the submodule alone. The package's `__init__` runs either way, so the case's rule, which allows only the
submodule, is a violation, as on the base. Without a submodule, a perhaps, a cause; the plain module's arm alike. A rule's target in
such a module was not known already (`defined.rs`).

Cases in the set `cycles`: three rules, one for `globals()`, one for `importlib.import_module` and one for a module that imports itself.
Red first by Python: the committed evaluator read each import otherwise than Python ran it. The generator makes the shape:
`globals()['{m}'] = 1` with `globals()['missing'] = 1` in `INITS`, and `globals()['X'] = 1` in `ANY`. With this reading taken out of the evaluator, Python's run of the imports stops it on seed 8506 project 20, of 480 projects of seeds 8501 to 8506; on the fix it passes. Sabotage rows: "binds: a
found module that may give itself a name is taken to lack it", "binds: a found module that imports itself is taken to lack what it sets
on itself", and "defined: a module given by importlib.import_module gives itself nothing".

**A package's own name.** The random step then met the same blind spot one step nearer: a package that gives itself the name
(`globals()['core'] = 1` in its own `__init__`, the generator's new shape). The import `from .. import core` read the package as binding
nothing, and took its submodule alone, while Python 3.13 binds `1` and loads no submodule (seed 8601 project 1, red on this branch
before the fix and green after, 0 of 6 rules differing). In the taking chain, a name a module binds nowhere in its symbol table, while
it may give itself names (`may_add`), is now not known, on both sides (`start`, the evaluator's `bound`). Case: "a name a package
gives itself by its globals, its submodule alone allowed", a violation by Python, as the base had it. Sabotage row: "binds: a name a
module may give itself and binds nowhere is taken as not bound".

The shape `from {t} import {m}` under `suppress` was narrowed to `from {t} import X as {m}`. It met a reading out of this record's scope:
an import in a `with` body is read as made ([bug 0845](../0845-an-import-in-a-with-body-is-read-as-made.md)). That record's fix restores it.

**The list is dropped (the second re-check of pull request #401).** The re-check found five more ways a module gets a name its code
never writes, each green on this branch where the base was red. Python 3.13 binds `util` through each, and never loads the submodule:

- an importer's `dynmod2.util = 1` (`u_attr`), and a third module's (`u_attr3`);
- a function's `__globals__` (`u_fglobals`);
- a traceback's `tb_frame.f_globals` (`u_tb`);
- the object `pkgutil.resolve_name` gives (`u_resolve`).

`u_attr` decides it. Any module that imports `m` holds `m`'s object, and may set any name on it. No list of forms in `m` itself can
make a lack certain, so the list above is not extended a third time. **Decided:** what a found module lacks is never certain. It is
not known, a cause, on both sides (`what_from_takes`), whatever forms the module holds, and so is what a found namespace package lacks,
whose object any importer may set a name on too (`ns_dyn`: `import nsp_set` / `nsp_set.util = 1`, which Python binds). Python raises
there unless something outside the module bound the name, so the cause is honest, and rare in working code. `may_add` is no longer
asked for this. It stays where it is used otherwise: a rule's target (`defined.rs`), and a package's own name in the taking chain
(`start`), where a lack is otherwise the import of its submodule (case `dyn_own2`, through `importlib.import_module`).

What it costs: a genuine lack is now not known, where it was a certain "binds no `x`". With a submodule of the name, the import reads
either the binding or the submodule, a cause or a violation; without one, a perhaps, a cause. Never a pass.

Cases in `cycles`: the five probes and `ns_dyn`, each a violation by Python, since the package's `__init__` runs, which a rule
allowing only the submodule does not allow. Red first: the committed evaluator read each import otherwise than Python ran it. The
generator keeps its shapes, and adds the reviewer's: `import {t}` / `{t}.missing = 1` in `INITS`, which the `suppress` shape
`from {t} import missing as {m}` takes. Sabotage rows: "binds: what a found module lacks is taken as certain" and "binds: what a
found namespace package lacks is taken as certain". The two rows of the list's `what_from_takes` forms are gone with the code.
One recorded answer changes, recorded again by the oracle: this record's own case "a name a package binds only by an import of what a found module lacks", a cause still, now "whether `lacks_found` binds `util` is not read". Its verdict written by hand moved with the decision, and [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md) says so. Every other set recorded again on 3.12 changed nothing. The trial's workspace, checked with a build of this tree, reads as before: 3 of 13 rules failing, the same three violations at one line.

## Verification

- [x] Red test written first, by Python: the set `cycles` (`known/src/lacks_found`, `lacks_declined`, `lacks_std` with a folder
      `stdlib/xml` on its path, and their importers) stopped the evaluator as it was, three imports Python raises on read as the package's
      binding. Recorded on 3.12 to 3.15 with the fix, no other answer of any set changed (`rule_cases`).
- [x] The random generator makes each shape above, and the step's oracle sees it: seed 8424 project 74, seed 8427 project 59.
- [x] Sabotage row "binds: what an import takes of a found module is taken for certain".

- [x] The re-check of pull request #401: what a found module may give itself is not known, red first by Python, the generator's shape, three rows.

- [x] The second re-check of pull request #401: what a found module or namespace package lacks is never certain; red first by Python with the reviewer's five probes, two rows.

Deferred: none
