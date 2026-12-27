# Bug 0840: a name bound only where a condition holds is read as bound in a package whose path is read

## Status

- **State:** Fixed — 2026-12-19, on the branch `eess-py-bindings`: what an import takes of a name the module binds by its own statements only on some ways through it is not known, in the engine and the evaluator.
- **Severity:** High — a false green. `onlyImport` passes `from pkg import util` as taking what `pkg` binds, where Python raises
  `ImportError`, for `pkg` binds `util` only under a condition that does not hold, or binds it and takes it away again.
- **Origin:** self-found · the re-check of the later commits of pull request #395 (the branch of
  [bug 0791](./0791-a-name-a-star-import-gives-only-by-an-import-that-fails-is-read-as-bound.md)), 2026-12-19
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-19

## Symptom

Each `__init__` below is a package `pX` of a root `known/src`, and `known/src/takes_pX.py` says `from pX import util`. The rule is
`onlyImport(files("src/pX/__init__.py"))` asked of `src/takes_pX.py`: it is green exactly where the import is read as taking `pX`'s
binding.

```python
# a_cond0/__init__.py
if False:
    util = 1
```

```python
# b_del0/__init__.py
util = 1
del util
```

```python
# k_cond_found/__init__.py   (provider.py, beside it, defines util)
if False:
    from provider import util
```

Python 3.13 and 3.15 raise `ImportError` on each `from pX import util`. The engine and the reference evaluator are green on each, and
agree, so the comparison of the two cannot see it; Python's own run of the import (`ran_as_found`) stops the evaluator on each. The
same with a declined import beside it (`try: from widened.nothere import util`, `widened` calling `extend_path`) is green alike. The same
`__init__` with `extend_path` put first is a cause on both sides.

## Reproduction

Make the fixture above, a set in the form of `native/conformance/cases/py-rules/cycles`, and record it with
`python3 -I native/conformance/record/py/rules.py <set> python3.13`: it stops with "Python raises ImportError, and it is read as …".

## Root cause

`binds_otherwise` (`native/crates/eess-py-native/src/bindings.rs`) answers that the module binds the
name for any assignment with a value, and a found import answers it for certain, whatever condition is over it or whatever `del` comes
after. `Modules::named_from` (`native/crates/eess-py-native/src/modules.rs`) asks `always_binds` of a package that sets its own path, and
not of one whose path is read: there `Binds::Yes` is taken as the package's binding with nothing more asked. The evaluator reads it alike.

## Fix

Asking `always_binds` in the branch whose path is read, as the re-check proposed, would make two shapes Python binds for certain a
cause: a top-level `try` whose body and every handler bind the name (`try: from provider import util` / `except ImportError: util = None`),
and a name a `*` import gives. `always_binds` asks of one statement at the top, for its own question (which of the binding and the
submodule an import takes). What this record needs is whether the module's own statements bind the name on every way through it:

- **`binds_on_every_way`** (`native/crates/eess-py-native/src/bindings.rs`, and the evaluator's of the same name in
  `native/conformance/record/py/rules.py`): a statement at the top that binds it; an `if` each of whose branches does, an `else` among
  them; a `try` whose body and each handler do, or whose `finally` does; a `with` that does; nothing after it that may take it away
  (`Unbinds`, the evaluator's `unbound`). New, as `always_binds` answers another question; kept per file and name (`Memo::every_way`,
  which answers the field list's question as `always` does: of the file's text and the name alone).
- **`binds_taken`** (the evaluator's `bound_taken`): what an import takes of a package's or module's binding, `binds` but not known
  (`Binds::Unknown`) where the name is a symbol of the module's own, not one a function's `global` or a `:=` sets, and it is bound on
  some ways only. Asked only by the import rules (`named_from`, and the arm of `named_things` for a module that is no package). The
  names walk keeps asking `binds` and `star_binds`, whose `Yes` with `always_binds` already says "binds it only where a condition holds"
  of a builtin's name; the first form of the fix, in `start`, changed three of its verdicts written by hand in the set `calls`.

What each consumer does with `Unknown` where it had `Yes`:

- `named_from`, a package with a submodule of the name: `Yes` was `Takes::Bound` only with `always_binds`, else `Either`; `Unknown` is
  `Either`. A binding on every way follows from `always_binds`, so each `Yes` that is now `Unknown` was `Either` already: no change.
- `named_from`, a package that sets its own path: `Yes` with `always_binds` named nothing more, all else a perhaps: no change, likewise.
- `named_from`, a package whose path is read, no submodule: `Yes` named nothing more and the import passed; `Unknown` is a perhaps,
  "whether `pkg` binds `util` is not read": `onlyImport` a cause, `notImport` a cause only where a target may name the file, and a link
  that may be none in a cycle. This record's fix.
- The arm of a module that is no package: `Unknown` named a perhaps only where another file bears the name, so a module of this shape
  still passed; that is [bug 0841](./0841-a-plain-module-s-name-not-known-passes-where-one-not-bound-is-red.md), fixed after this.

A name the module binds by its own statement under a condition, beside a `*` import that always gives it, is now a cause where Python
binds it: a loss of precision, not a pass.

The random generator makes each shape now: `INITS` (`native/conformance/record/py/random_rules.py`) holds `if not __name__:` with
`{m} = 1`, `{m} = 1` with `del {m}` in a package whose path is read, and `if not __name__:` with `from {t} import X as {m}`. With the
evaluator as it was, Python's own run of the imports stops it on 9 of 1,600 projects of seeds 8401 to 8420, among them seed 8405
project 15 (`from app import core`, where `app` binds `core` only under a condition) and seed 8409 project 57; on the fix both differ in
nothing.

## The re-check of pull request #401

The review found two holes in `binds_on_every_way` as this record built it. Python decides both:

- **A `with` body.** It was read as running to its end. But a context manager may swallow what the body raised before the binding
  (`with contextlib.suppress(ZeroDivisionError): 1 / 0; util = 1`), and Python then raises on `from m import util`. A `with` now binds
  on every way only by its `as` targets: they are bound before the body runs, and `__exit__` is not called where `__enter__` raises
  (`with open(__file__) as util`, which Python binds, stays certain). This applies on both sides.
- **A name a `*` gives.** Where the `*` source binds the name by its own statements only on some ways, it was read as certain
  (`from cprov import *`, with `cprov` binding `util` only under a condition). In the taking chain (`start` with `as_star`, the
  evaluator's `star_binds` with `taking`), the source is now asked as `binds_taken` asks the module itself, and such a binding is not
  known. Python's run of the imports (`ran_as_found`) excused this shape in a plain module, by a clause meant for a cycle. The excuse
  now holds only where the source binds the name on every way, which is the cycle case.

What each consumer does where `Yes` becomes `Unknown`: as this record's first table says. A package with a submodule of the name takes
either; one without, a perhaps, a cause; the plain module's arm a perhaps ([bug 0841](./0841-a-plain-module-s-name-not-known-passes-where-one-not-bound-is-red.md)).
A `with` that binds by a context manager that swallows nothing (`with open(f): util = …`) is now a cause where Python binds: a loss of
precision, not a pass.

Cases in the set `cycles`:

- the `with` shape, in a package and in a plain module;
- the reviewer's `with contextlib.suppress(ImportError): from os import nothere as util`;
- a `*` of a source that binds conditionally, in a package and in a plain module;
- two controls Python binds and that stay green: a `with … as` target, and a `*` of a source that binds on every way.

Red first by Python: the committed evaluator read the five shapes otherwise than Python ran them; the plain `*` was hidden by the
excuse. The generator makes the `with` shape: `with contextlib.suppress(ZeroDivisionError): 1 / 0` and then the binding, in `INITS` and
`ANY`. The `*` shape it made already, by combination. With the `with` reading taken out, Python's run stops the evaluator on seed 8501 project 63 and seed 8502 project 21, of 480 projects of seeds 8501 to 8506; on the fix both pass. With the `*` reading taken out, none of the 480 stops: the generator reaches the shape only by combination. Python's oracle shows it in the recorded set instead: `cond_star` and `cond_star_plain` stop the committed evaluator, the plain one only once the excuse is narrowed. Sabotage rows: "binds: a with binds on every way by its body" and
"binds: what a star takes of a module that binds the name on some ways is taken for certain".

**A name `__all__` lists.** The same cause, the certainty of what a `*` gives, held where the source's `__all__` lists the name:
the listed branch read `Yes` before the source's own statements were asked. With `__all__ = ['util']` and `util` bound only under a
condition that does not hold, Python 3.13 raises `AttributeError` at the `*` itself, so `from pkg import util` raises. The listed
branch (`start` with `as_star`; the evaluator's `star_binds`) now asks the same question, shared as `binds_on_some_ways`, and such a
name is not known. Cases in `cycles`: the package and the plain module, each a cause by hand. Red first: the committed evaluator read
both green. Python's run of the imports cannot see this shape: the package's own `*` raises as it runs, so the oracle counts the
import as skipped. The random step sees it only as a difference between the engine and the evaluator. The generator makes the shape
(`__all__ = ['{m}']` with `{m}` bound under a condition, in `INITS`). Sabotage row: "binds: what a star takes of a name **all** lists
and the module binds on some ways is taken for certain". With this reading taken out of the evaluator, seed 8602 (80 projects) differs in nothing: the shape needs a `*` of a module the generator gave the combined shape, and an import of that name. The recorded cases and their verdicts written by hand carry it.

## Verification

- [x] Red test written first, by Python: the set `cycles` (`known/src/cond_bound`, `bound_deleted`, `cond_imported`, `provider.py`,
      and their importers) stopped the evaluator as it was, three imports Python raises on read as the package's binding. Recorded on 3.12
      to 3.15 with the fix: the three a cause by hand, two controls Python binds (`tried_both`, `either_branch`) as they were, no other answer
      of any set changed (`rule_cases`).
- [x] The random generator makes each shape above, and a seed shows it: seed 8405 project 15 and seed 8409 project 57 differ in nothing.
- [x] Sabotage row "binds: a name a module binds only on some ways is taken for certain".

- [x] The re-check of pull request #401: a `with` body and a `*` of a source that binds on some ways are not certain, red first by Python, the generator's shape, two rows.

- [x] A name `__all__` lists, which the `*` source binds only on some ways, is not known: red first by Python, the generator's shape, a row.

Deferred: none
