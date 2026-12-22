# Bug 0694: eess-py judges code CPython refuses when it compiles it

## Status

- **State:** Draft — reproduced 2026-12-13 on the branch `eess-py`; not built, owned by
  [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7.
- **Severity:** Medium — a wrong verdict: eess-py judges, and passes, a file CPython refuses to run. Not High, for no
  code that Python runs is passed: the project fails wherever Python imports it.
- **Origin:** self-found · the testing review of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 17–19 (2026-12-13), and
  [spike 0693](../spikes/0693-how-eess-py-proves-what-a-name-resolves-to.md)'s cases.
- **Reported:** 2026-12-13

## Symptom

`ast.parse` accepts each of these, and CPython refuses each with a `SyntaxError` when it compiles the
module (its symbol table or its compiler), on the versions named:

- `class C:` with `ys = [(w := v) for v in range(3)]` in its body: "assignment expression within a
  comprehension cannot be used in a class body", 3.12 to 3.15;
- `from os import *` in a function: "import \* only allowed at module level", 3.12 to 3.15;
- a comprehension in a class's annotation or type-parameter scope (`type Pairs = list[[k for k in
range(2)]]` in a class body): "Cannot use comprehension in annotation scope within class scope",
  3.12 only;
- a `lazy` import in a function, a class or a `try`, and `lazy from os import *`, 3.15.

eess-py-native reads each as valid on every version and gives its facts.

## Reproduction

`native/conformance/cases/py-facts/facts/inputs/scope-class-visible-comprehension.py`: CPython 3.12.15
answers the `SyntaxError`, recorded; eess-py-native answers facts, a known difference of the set that
names this bug.

## Root cause

eess-py's validity is what `ast.parse` accepts ([plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s Proof table). The errors CPython raises
after parsing, in `symtable.c` and the compiler, are not part of it; the recorder now records them as
each version's answer, so the cases can see them.

## Fix

In task 7, with the grammar of each version: the errors `symtable.c` and the compiler raise for a
module eess-py reads (the list above, `nonlocal` at module level or without a binding, a name both
`global` and `nonlocal`, a `return` or `yield` outside a function, and the rest of the compiler's),
each answered with CPython's message and place on the versions that raise it, recorded as cases.

The design is [spike 0861](../spikes/0861-what-eess-py-needs-to-refuse-what-each-cpython-refuses.md)'s: Ruff's own checker, already vendored, over
eess-py's scopes. It closes all but a list of a dozen, which the spike names; the sources are in `native/conformance/cases/py-parse/ruff`.

## Verification

- [ ] `scope-class-visible-comprehension.py · 3.12` leaves the known differences of the facts set.
- [ ] A case for each error above, on each version, answered as CPython answers.
- [ ] Its two rows in `packages/py/tests/test_fail_closed.py` (`REJECTED`: `return` outside a function, an argument named
      twice), strict expected failures until then, are plain ones.
