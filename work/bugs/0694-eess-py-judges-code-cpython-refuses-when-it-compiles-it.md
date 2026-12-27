# Bug 0694: eess-py judges code CPython refuses when it compiles it

## Status

- **State:** Parked — what CPython's symbol table refuses, and what its code generator refuses that one place of the file shows, is built
  (2026-12-22, parts (b) and (c) of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7). The rest is left on purpose: each form takes a copy of the
  code generator's own state or of its words, and no file outside the tests of Python and of Ruff was found to have one. **Reopens on:** a file of a project that has one.
- **Severity:** Medium — a wrong verdict: eess-py judges, and passes, a file CPython refuses to run. Not High, for no
  code that Python runs is passed: the project fails wherever Python imports it. Of the 10,405 files of the wide comparison four are left, all Ruff's own tests of these errors.
- **Origin:** self-found · the testing review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 17–19 (2026-12-13), and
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

eess-py's validity is what `ast.parse` accepts ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s Proof table). The errors CPython raises
after parsing, in `symtable.c` and the compiler, are not part of it; the recorder now records them as
each version's answer, so the cases can see them.

## Fix

In task 7, with the grammar of each version: the errors `symtable.c` and the compiler raise for a
module eess-py reads (the list above; `nonlocal` at module level or without a binding, a name both
`global` and `nonlocal`, a `return` or `yield` outside a function, and the rest of the compiler's),
each answered with CPython's message and place on the versions that raise it, recorded as cases.

**Built, part (b):** the walk of `src/scopes.rs`, which is CPython's symbol table, meets the table's errors where CPython does (`src/scopes/refusals.rs`), and those of the code generator that one place and
its scope show (`src/scopes/code.rs`); why not Ruff's checker is in [spike 0861](../spikes/0861-what-eess-py-needs-to-refuse-what-each-cpython-refuses.md). `py-parse/compile` holds each beside its nearest form that runs.

**Built, part (c):** `break`, `continue` and `return` in an `except*`; an f-string or a t-string as a pattern or a mapping's key; a `*x` of a target or a sequence pattern after 255 others; and an integer of more
than 4,300 decimal digits (`src/checks.rs`), by the limit that Python has where nothing sets another. A default of `*Ts` or `**P` is refused on 3.12 since part (a), with the version's grammar.

**Left, each but the last three a known difference of the sets that names this bug:**

- **what takes the code generator's own state**, not built by decision (2026-12-22): the names a pattern has bound so far ("multiple assignments to name 'x' in pattern", "alternative patterns bind
  different names"), a mapping pattern's keys compared as values ("mapping pattern checks duplicate key"), and twenty blocks nested ("too many statically nested blocks");
- **a docstring that holds a surrogate**, 3.13 to 3.15: CPython's words name the characters by their place in the docstring once its indentation is taken off, which is a copy of that step;
- **a format spec nested four deep** ("f-string: expressions nested too deeply"): the tokenizer's own count, for one source of CPython's tests;
- **a `*x` in the subscript of a target annotated and given no value** (`a[*b]: int`: "can't use starred expression here", 3.12 to 3.15): CPython visits such a subscript part by part, which nothing else does.
  Found in the made programs of 2026-12-23; no set holds one. So with a `*x` in a tuple in parentheses there (`a[(*x,)]: T`);
- **a keyword in other letters** (`Ｔrue = 1`, `𝕋𝕣𝕦𝕖 = 1`), 3.13 to 3.15: a name is read in its normal form (NFKC), which is then `True`, and CPython raises `ValueError`, "identifier field can't represent 'True'
  constant", of the tree it built. 3.12 runs it;
- **an `await` or an asynchronous comprehension in the annotation of a local name**, in a generator that returns a value: "'return' with value in async generator", 3.12 and 3.13, whose symbol
  table takes the generator for an asynchronous one by what is in the annotation. 3.14 and 3.15 refuse the annotation itself, and so does eess-py.

The last two were found by the review of parts (a) to (c), in made programs (2026-12-23); no set and no real file holds one.

**Two errors in one file.** eess-py names one, as CPython does, and not always the same one: of the code generator's errors it names the first in the source, where CPython names the first its generator
meets (a value before its targets, the keywords of a call before its arguments); and of two `nonlocal`s that cannot be meant in one module, the first in the source. Both refuse the file.

## Verification

- [x] `scope-class-visible-comprehension.py · 3.12` leaves the known differences of the facts set.
- [ ] A case for each error above, on each version, answered as CPython answers; `docstring-with-a-surrogate.py` and `integer-of-4301-digits.py` of `py-parse/forms`
      leave its known differences.
- [x] Its two rows in `packages/py/tests/test_fail_closed.py` (`REJECTED`: `return` outside a function, an argument named
      twice), strict expected failures until then, are plain ones.
