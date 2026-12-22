# Bug 0694: eess-py judges code CPython refuses when it compiles it

## Status

- **State:** Draft — partly built; reproduced 2026-12-13 on the branch `eess-py`; what the symbol table refuses and most of what
  the code generator does is built (2026-12-22, part (b) of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7); the list below is left, owned by its part (c).
- **Severity:** Medium — a wrong verdict: eess-py judges, and passes, a file CPython refuses to run. Not High, for no
  code that Python runs is passed: the project fails wherever Python imports it. Of the 10,405 files of the wide comparison four are left, all Ruff's own tests of these errors.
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

**How much, before part (b):** 306 of the 2,260 answers of the corpus, and 1,861 of the 21,452 of CPython's own tests (`py-parse/ruff`, `py-parse/cpython`); of the 10,405 files of the wide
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
module eess-py reads (the list above; `nonlocal` at module level or without a binding, a name both
`global` and `nonlocal`, a `return` or `yield` outside a function, and the rest of the compiler's),
each answered with CPython's message and place on the versions that raise it, recorded as cases.

**Built, part (b):** the walk of `src/scopes.rs`, which is CPython's symbol table, meets the table's errors where CPython does (`src/scopes/refusals.rs`), and those of the code generator that one place and
its scope show (`src/scopes/code.rs`); why not Ruff's checker is in [spike 0861](../spikes/0861-what-eess-py-needs-to-refuse-what-each-cpython-refuses.md). `py-parse/compile` holds each beside its nearest form that runs.

**Left, for part (c)** where it is a plain line or two, and a known difference of the sets where it is not:

- `break`, `continue` and `return` in an `except*`;
- an f-string or a t-string as a pattern ("patterns may only match literals and attribute lookups"), and a format spec nested three deep;
- the two forms of the review, above, and on 3.12 a default of `*Ts` or `**P`;
- a star in a target or a sequence pattern after 255 others ("too many expressions in star-unpacking assignment"): in no source of the sets;
- **what takes the code generator's own state**, not built by decision (2026-12-22): the names a pattern has bound so far ("multiple assignments to name 'x' in pattern", "alternative patterns bind
  different names"), a mapping pattern's keys compared as values ("mapping pattern checks duplicate key"), and twenty blocks nested ("too many statically nested blocks").

**Two errors in one file.** eess-py names one, as CPython does, and not always the same one: of the code generator's errors it names the first in the source, where CPython names the first its generator
meets (a value before its targets, the keywords of a call before its arguments); and of two `nonlocal`s that cannot be meant in one module, the first in the source. Both refuse the file.

## Verification

- [x] `scope-class-visible-comprehension.py · 3.12` leaves the known differences of the facts set.
- [ ] A case for each error above, on each version, answered as CPython answers; `docstring-with-a-surrogate.py` and `integer-of-4301-digits.py` of `py-parse/forms`
      leave its known differences.
- [x] Its two rows in `packages/py/tests/test_fail_closed.py` (`REJECTED`: `return` outside a function, an argument named
      twice), strict expected failures until then, are plain ones.
