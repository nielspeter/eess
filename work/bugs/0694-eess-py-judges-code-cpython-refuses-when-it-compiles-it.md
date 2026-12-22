# Bug 0694: eess-py judges code CPython refuses when it compiles it

## Status

- **State:** Draft — reproduced 2026-12-13 on the branch `eess-py`; not built, owned by
  [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7, parts (b) and (c).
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

Two more, of what is in a string and in a number (review of pull request #407, 2026-12-22):

- a docstring that holds a surrogate (`"\ud800"`): `UnicodeEncodeError`, "'utf-8' codec can't encode character '\ud800' in position 0:
  surrogates not allowed", 3.13 to 3.15; 3.12 runs it;
- an integer of more than 4,300 decimal digits: "Exceeds the limit (4300 digits) for integer string conversion", 3.12 to 3.15, from the parser itself.

**How much:** 306 of the 2,260 answers of the corpus, and 1,861 of the 21,452 of CPython's own tests (`py-parse/ruff`, `py-parse/cpython`); of the 10,405 files of the wide
comparison, 188, 191, 194 and 197 on the four versions, all but one of them Ruff's own tests.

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

The grammar of each version is built (task 7, part (a)): what is left is part (b), Ruff's checker, and part (c), the list, with the two forms of the review and a format
spec nested three deep in it. The design is [spike 0861](../spikes/0861-what-eess-py-needs-to-refuse-what-each-cpython-refuses.md)'s: Ruff's own checker, already vendored, over
eess-py's scopes. It closes all but a list of a dozen, which the spike names; the sources are in `native/conformance/cases/py-parse/ruff`.

## Verification

- [ ] `scope-class-visible-comprehension.py · 3.12` leaves the known differences of the facts set.
- [ ] A case for each error above, on each version, answered as CPython answers; `docstring-with-a-surrogate.py` and `integer-of-4301-digits.py` of `py-parse/forms`
      leave its known differences.
- [ ] Its two rows in `packages/py/tests/test_fail_closed.py` (`REJECTED`: `return` outside a function, an argument named
      twice), strict expected failures until then, are plain ones.
