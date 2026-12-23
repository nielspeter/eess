# Bug 0933: every relative import of a module that sets attributes by a computed name is not known

## Status

- **State:** Draft. Measured; two rules are worked out and counted, neither is built. The second leaves a known gap, so which of them is taken, if any, is the
  owner's to decide.
- **Severity:** Medium. A false red that no waiver applies to, on code that every Python author writes: 916 modules of 102,414, in 135 of 314 projects.
- **Origin:** self-found · the review of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42, one import rule over httpx: 35 findings, all of one module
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

[Bug 0846](./fixed/0846-a-package-a-module-sets-through-its-globals-is-not-read.md) takes any module that may give itself names (`may_add_by`,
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
spells `__package__`: as a string, a keyword, or a name or an attribute that is stored. It leaves 314 modules in 85 projects, and no finding in httpx.

What the second lets pass is a name that the project's source does not spell where it is set, tried with Python 3.12 to 3.15, which takes the other package in each:

- put together as it runs: `setattr(x, "__pack" + "age__", "other")`;
- copied from another module, where the names are collected in one function and set in another;
- read from data: `for k, v in json.loads(text).items(): setattr(x, k, v)`. No file of the 314 projects that is not Python spells `__package__`.

43 forms were run each way, spelled and put together, on the four versions. Spelled, 41 are a cause by the second rule; the other two are the last two of the list, where nothing in
the source spells it. Put together, 11 more are green: the module's own import of itself (two forms) or `import_module` of its name written out (two), `inspect.getmodule(f)`, a function's
`__globals__`, a frame handed to a function that writes its globals, what a call answers, and a parameter or a method that is handed the module (three).

## Next

The owner's decision. The scripts that counted and ran the forms are not kept in the repository: a build writes its own cases.

## Verification

- [ ] The rule is decided
- [ ] Red test written first: the module above, green; and each form that stays a cause, red
