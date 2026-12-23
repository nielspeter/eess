# Bug 0933: every relative import of a module that sets attributes by a computed name is not known

## Status

- **State:** Fixed. The owner decided on 2026-12-23: the rule by where the name comes from, with its small gap written down ([bug 0947](../0947-a-package-that-a-module-sets-by-a-name-its-project-does-not-spell-is-not-seen.md)).
- **Severity:** Medium. A false red that no waiver applies to, on code that every Python author writes: 916 modules of 102,414, in 135 of 314 projects.
- **Origin:** self-found · the review of [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42, one import rule over httpx: 35 findings, all of one module
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

```python
from .other import X


class R:
    def __setstate__(self, state):
        for name, value in state.items():
            setattr(self, name, value)
```

"what `from .other import X` imports is not known: this module may set its own `__package__`, from which Python reads its relative imports; import by the module's
full name". Python, on 3.12 to 3.15, keeps the module's own package. The finding cannot be suppressed.

## Root cause

[Bug 0846](./0846-a-package-a-module-sets-through-its-globals-is-not-read.md) takes any module that may give itself names (`may_add_by`,
`native/crates/eess-py-native/src/defined.rs`) for one that may set its own `__package__`. `may_add` is broad: any `setattr`, any `vars`, any read of
`sys.modules`, any `import_module`. What is set, and on what, it does not ask.

## Measured

Over the 314 projects of the reviews (102,414 modules, tests and all), the import rule and the cycles rule: 11,214 and 8,617 findings say this alone. Which
forms do it, read from the sources by a script; a module may have several:

| form                                    | modules | nothing else |
| --------------------------------------- | ------- | ------------ |
| `setattr` on a method's first parameter | 154     | 96           |
| `setattr` on a local variable           | 134     | 76           |
| `setattr` on another parameter          | 132     | 81           |
| `import_module()`                       | 113     | 78           |
| `__import__()`                          | 79      | 35           |
| `setattr` with the name written out     | 76      | 54           |
| `globals()`                             | 74      | 47           |

`__package__` is spelled, but where it is only read, in 22 of the 314 projects.

## Two rules

**By what it is set on.** No cause where that is another object for certain: a method's first parameter, a class of the module's own. It leaves 731 of the 916 modules.

**By where the name comes from.** A computed name has to come from somewhere. A cause, as today, where a module works on its own namespace by an expression
that says so (`globals()`, `vars()` or `locals()` at its top, written to by a computed key, updated or handed on; `exec`, `eval`; a frame's globals; `sys.modules` by a computed
key; `import_module(__name__)`), and where it copies names from another thing in the function that sets them. Every other form is a cause only where the project
spells `__package__`: as a string, a keyword, or a name or an attribute that is stored. It leaves 314 modules in 85 projects by the script,
329 with what was settled as it was built, and no finding in httpx.

What the second lets pass is a name that the project's source does not spell where it is set, tried with Python 3.12 to 3.15, which takes the other package in each:

- put together as it runs: `setattr(x, "__pack" + "age__", "other")`;
- copied from another module, where the names are collected in one function and set in another;
- read from data: `for k, v in json.loads(text).items(): setattr(x, k, v)`. No file of the 314 projects that is not Python spells `__package__`.

43 forms were run each way, spelled and put together, on the four versions. Spelled, 41 are a cause by the second rule; the other two are the last two of the list, where nothing in
the source spells it. Put together, 11 more are green: the module's own import of itself (two forms) or `import_module` of its name written out (two), `inspect.getmodule(f)`, a function's
`__globals__`, a frame handed to a function that writes its globals, what a call answers, and a parameter or a method that is handed the module (three).

## Fix

The second rule. `sets_own_package` (`native/crates/eess-py-native/src/bindings.rs`) still asks first whether a module may give itself names (`may_add`), so the rule only
narrows. Then one of two must hold: its code works on its own names, hands a frame on or copies names in one function; or some file of the project spells `__package__` where it may
be set. The first is read from the parse once, with the module's facts (`native/crates/eess-py-native/src/own_package.rs`), as `own_path.rs` reads what a package does with its
`__path__`. For the second, a file that does not parse or that the walk left out
spells it where its text holds the name; one that eess-py declines (another encoding, nested too deeply) and a root outside the project's folder always do.

Three things were settled as it was built:

- **A keyword counts as spelled** (`State(__package__="other")`), as a parameter does.
- **A copy in one function is a cause, a method's own `self` as well.** `R.copy(other, me)`, called by hand, hands a module to a method as its `self`, and Python takes the other
  package. It costs seven files, in four projects: in five of them a method makes a
  clone of its object (moto's `__deepcopy__`, Jinja2's `Frame.copy`, a `copy` of Mercurial's, two of SQLAlchemy's), in one it merges another object's values into its own
  (SQLAlchemy's reflection), and in one it empties its object's `__dict__` and fills it again (Jinja2's nodes).
- **`inspect.stack()[0].frame.f_globals[…]` stays unseen**, as it was before: `may_add` does not know it, nor any builtin beside a `*` import. That is
  [bug 0948](../0948-a-module-that-gives-itself-names-beside-a-star-import-is-not-seen-to.md), a false green of its own.

## What it changes

Counted by the engine over the same 314 projects, the import rule and the cycles rule:

|                                         | before | after |
| --------------------------------------- | ------ | ----- |
| modules in doubt                        | 916    | 345   |
| projects with one                       | 135    | 87    |
| findings of the import rule that say so | 11,214 | 5,193 |
| findings of the cycles rule that say so | 8,617  | 3,635 |

No module is in doubt that was not. In the place of the findings that went, 709 violations of the import rule and 10,372 imports in a cycle can now be seen, and some causes of other
records, such as a package that sets its own `__path__`.

17 of the 345 are in two projects, sympy and nltk, which hold files that are nested too deeply for eess-py to parse. Such a file runs, and may write the name in a way that its text does
not show, so it counts as spelling it. It has a finding of its own; left out by `ignore`, it is read by its text, and the 17 are known.

30 of the 571 modules that are no longer in doubt, drawn by lot, were read, and a minimal copy of what each does was run by Python 3.12 to 3.15: none sets its module's `__package__`, and
every relative import takes the module's own package.

The count found two mistakes of the fix's first form, each now with a case that was red first and a row. Beside a `*` import `globals()` was not recognised as a way to work on the
module's own names, so a module that has another way on [bug 0846](./0846-a-package-a-module-sets-through-its-globals-is-not-read.md)'s list as well was in doubt before and not after, a false green in netbox's settings; `own_beside_a_star.py` in the set `package` holds it now. And any file that does not parse counted as spelling
the name, whatever its text, which held 40 modules too many.

## Verification

- [x] Red test written first: the recorded set `package`, 19 rules, by CPython 3.12 to 3.15. The engine before is red on the 16 forms of `setattr` and its like that
      give no module its `__package__`, on the name a package takes by a relative import beside one, and on a cycle through one. Python itself was run on each of the 69 modules that
      takes `util` by a relative import, on all four versions, and takes the package the verdict says.
- [x] Each form that stays a cause, red by its line: 39 forms that work on the module's own names, hand a frame on or copy names in one function; a method that copies its own `self`; and a `setattr` where
      the project spells the name as a keyword, in a text, in a text of two pieces, as an attribute or a parameter, in a file that does not parse or that the rule leaves out, and where a file in another encoding or under a root outside the project's folder may.
- [x] What passes, green and marked as wrong in its verdict: three rules, for [bug 0947](../0947-a-package-that-a-module-sets-by-a-name-its-project-does-not-spell-is-not-seen.md).
- [x] It only narrows: every module of a recorded answer that "may set" its own `__package__` has one of the ways [bug 0846](./0846-a-package-a-module-sets-through-its-globals-is-not-read.md) asked for (a test of the crate), and no answer of the other
      recorded sets moves. Over the 314 projects, no module is in doubt after that was not before.
- [x] 84 sabotage rows ("own package:"), each broken alone in a copy: all red. Four survived at first. Three had no unit test that saw them, and got one; the fourth got a recorded rule, for a root
      outside the project's folder.

Deferred: none
