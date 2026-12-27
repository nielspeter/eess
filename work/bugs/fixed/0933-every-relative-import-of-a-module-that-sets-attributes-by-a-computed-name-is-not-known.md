# Bug 0933: every relative import of a module that sets attributes by a computed name is not known

## Status

- **State:** Fixed — 2026-12-25, out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25): eess-py judges the source as it is written, and the guess that a module with `setattr`, `globals()`, `vars()` or `sys.modules` somewhere may set its own `__package__` is gone with every other reader of it. No declaration by the rule's author was built: there is nothing left to declare.
- **Severity:** Medium. A false red that no waiver applies to, on code that every Python author writes: 916 modules of 102,414, in 135 of 314 projects.
- **Origin:** self-found · the review of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42, one import rule over httpx: 35 findings, all of one module
- **Reported:** 2026-12-23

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

`__package__` is spelled, but where it is only read, in 22 of the 314 projects. As far as their text shows, none sets a module's own.

The first count was on a fetch that is gone. The 314 projects were fetched again, each pinned to a version or a commit: `~/.cache/eess-py-corpus` on the machine the reviews run on, with the pins in
`list.json` beside it (what it is, its name, its files, the version or the commit). The 916 modules are all in it. Rules 2b to 3b were counted on that fetch, by the prototype.

## The three rules, and why each fell

What each leaves in doubt, of the 916:

|                                              | left | freed | built       |
| -------------------------------------------- | ---- | ----- | ----------- |
| 1. by where the name comes from              | 345  | 571   | yes         |
| 2. harmless places, and nothing else beside  | 669  | 247   | yes         |
| 2b. the same, by what Python's own types say | 719  | 197   | a prototype |
| 2c. the same, closed by turning it round     | 740  | 176   | a prototype |
| 3a. harmless places alone, an object's own   | 649  | 267   | a prototype |
| 3b. harmless places alone, without that      | 697  | 219   | a prototype |

**1. By where the name comes from.** A computed name has to come from somewhere. A module stayed in doubt where its code works on its own names by an expression that says so (`globals()`,
`exec`, a frame, `sys.modules[…]`), or copies names from another thing in one function; and anywhere else only where the project spells `__package__`. It had a gap that was known and that the
owner had accepted: a name that nothing in the project spells, put together as it runs, copied in two steps, or read from data. Its review found two more, of another kind:
`sys.modules[__name__].__init__("other.x")`, where no name is computed at all, and a copy of another module's names in twelve spellings that the walk did not know. The rule listed what is harmful.

**2. Harmless places, and nothing else beside.** The rule was turned round. Each place where a module may give itself names had to have a form that is known to be harmless, and beside it the module
might take nothing by another way that is itself or its names. Python was asked with 10,826 modules, each way to have a module by each way to write to it in each place code stands, and the rule let none pass. But
129 of its 289 sabotage rows stayed green, and to ask Python what those rows guard found some 24 spellings that do pass, `os.sys.modules[__name__].__package__ = "other"` the plainest. The
second half was a list of what is harmful again. Two more forms of it were tried as prototypes:

- **2b** took the list from Python: which attributes of a module, a function and a frame are its names, give them or write to them. It let pass a builtin by another module's name
  (`codecs.builtins.exec(…)`), other code in a function (`here.__code__ = compile(…)`), another value in a closure's cell, a class's `__match_args__`, all attributes at once
  (`inspect.getmembers(here)`), and a private method taken off its class (`Mix._Mix__put`).
- **2c** put every name with two underscores in doubt unless it is known to be harmless. Of 97 further probes only what a library does passed, and a `__match_args__` written as a property. It frees the least, and by its measure 257 of 2,357
  modules that are known today, drawn by lot, would be in doubt: a module with a harmless place would be judged harder than one with none.

**3. Harmless places alone.** A module whose every place is harmless was to be judged as one that has no place. The claim is narrow: no place that the rule calls harmless is itself what writes the
package. It did not hold either.

- **3a**, where a name set on a method's own first parameter is harmless: whether that is the module depends on the whole module. `super().put(module, …)` in a classmethod, a method that hands its own object on,
  a closure's cell, `put.__defaults__`, and `module.__class__ = Lazy` each make it so.
- **3b**, without that form: a review of an hour found 18 modules in which the harmless place does the writing. A starred part shifts the place of a name in a tuple
  (`for a, b in [(*(), "safe", "__package__")]`); a comprehension's name was taken for the function's; a class body reads the module's name where its own is not bound yet; a place behind a parenthesis was no place
  (`(sys).modules`); and an attribute of the module sets the name that a loop gave. In 14 more the module or its names left a place that only read them,
  nine of them by `in`, which hands its left side to the code of its right. 3b does not free httpx, the case this bug was opened for: that is a method's own object.

## What follows from it

**To tell a harmless module from its text is a list without an end.** Whether listed by what is harmful or by what is harmless, each form was closed over the spellings that somebody had thought of, and each
time the next hour found another. The agreement of engine and evaluator said nothing of it, for both were written from the same list. What found the holes was to ask Python, and a sabotage row that stayed green.

What is known of the ways themselves does not go away with the rules. They pass today, in a module that has no place: [bug 0972](../rejected/0972-a-module-that-sets-its-own-package-by-an-attribute-is-read-as-known.md) for the
module's own code, [bug 0967](../rejected/0967-a-package-that-another-modules-code-sets-is-not-seen.md) for another module's, [bug 0962](./0962-a-star-import-that-binds-the-package-a-module-has-is-not-seen.md) and
[bug 0948](../rejected/0948-a-module-that-gives-itself-names-beside-a-star-import-is-not-seen-to.md) for a `*` import.

Two smaller things were learned:

- **`_convert`** is on `may_add_by`'s list as `enum`'s, and no Python from 3.12 on has it: `AttributeError` on each. Eleven of the 916 modules are in doubt for a function of their own of that name, and
  for nothing else. `_convert_` stays: by it a module can set its package, and none of the 314 projects calls it.
- **Where a module is in doubt by one place, the finding does not say which.** The rules named the line. That needs no rule and would help an author.

## Next

A proposal for a declaration: the rule's author says that these modules do not set their package, and the finding says how. It is not written yet.

## Verification

- [x] dropped-on-purpose — the guess is gone, and with it the question of a declaration (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): The declaration is decided
- [x] dropped-on-purpose — the guess is gone, and with it the question of a declaration (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Red test written first: the module above, declared, green; and one that is not declared, a finding as today
