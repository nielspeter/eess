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

## Verification

- [x] Red test written first, by Python: the set `cycles` (`known/src/lacks_found`, `lacks_declined`, `lacks_std` with a folder
      `stdlib/xml` on its path, and their importers) stopped the evaluator as it was, three imports Python raises on read as the package's
      binding. Recorded on 3.12 to 3.15 with the fix, no other answer of any set changed (`rule_cases`).
- [x] The random generator makes each shape above, and the step's oracle sees it: seed 8424 project 74, seed 8427 project 59.
- [x] Sabotage row "binds: what an import takes of a found module is taken for certain".

Deferred: none
