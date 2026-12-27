# Spike 0861: what eess-py needs to refuse what each CPython refuses

Run 2026-12-22, inside a two-hour box: the design of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7, brought
back for a decision before it is built. The code of the spike is scratch and is not kept; its inputs are named below.

## The question

eess-py's parser is read at Ruff's newest grammar whatever Python the project runs, and what CPython refuses after its
parse (its symbol table and its compiler) is read as valid ([bug 0694](../bugs/0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md),
[bug 0692](../bugs/fixed/0692-eess-py-accepts-an-unknown-future-feature-cpython-3-14-refuses.md)). How far is that from CPython, and what is
the smallest thing that closes it without refusing one file that Python runs?

## Measured

Three sets of sources, each answered by CPython 3.12.15, 3.13.16, 3.14.8 and 3.15.0 (`ast.parse`, then `compile`):

- **the corpus**: the 565 sources Ruff's parser is tested on (`py-parse/ruff`, tasks 9 and 10);
- **CPython's own tests**: 5,363 sources, every string that looks like code and every doctest example of 33 test files of
  CPython 3.15.0 (`test_syntax`, `test_named_expressions`, `test_patma`, `test_type_params`, `test_coroutines` and the rest),
  which Ruff did not write;
- **real code**: the 10,405 files of the wide comparison, on 3.12 and 3.15.

"Passed" is a file CPython refuses and eess-py reads as valid; "refused" a file CPython runs and eess-py refuses.

|                                | 3.12       | 3.13      | 3.14      | 3.15       |
| ------------------------------ | ---------- | --------- | --------- | ---------- |
| the corpus, passed, today      | 107        | 97        | 95        | 85         |
| with the design                | 5          | 3         | 3         | 3          |
| CPython's tests, passed, today | 658        | 616       | 587       | 490        |
| with the design                | 50         | 30        | 30        | 30         |
| real code, passed, today       | 292        | not asked | not asked | 207        |
| with the design                | 12         | not asked | not asked | 5          |
| real code, refused             | 0 of 9,753 | not asked | not asked | 0 of 9,839 |

No file of real code is refused that Python runs, before or after. Of CPython's tests, five are refused on 3.12 today and one on
the others: a line break in the format spec of an f-string in single quotes, which 3.12 takes (four sources), and
`1 <> 2` under `from __future__ import barry_as_FLUFL`. The design as spiked refuses three more, `await` in a
comprehension inside a generator expression, by a fault of the spike's own context (below).

## What closes it

**Ruff has both halves, in the crate that is already vendored, and eess-py asks for neither.**

1. **The grammar of a version.** `ParseOptions::with_target_version`, and `Parsed::unsupported_syntax_errors`: each form
   that a version does not have, with its place. It gives `lazy` imports before 3.15, type parameters' defaults
   before 3.13, unparenthesized `except` lists, t-strings, unpacking in comprehensions, and `f((a)=1)`, which no version takes.
2. **What is refused after the parse.** `SemanticSyntaxChecker` (`semantic_errors.rs`), a checker that a host drives over the tree,
   asking the host fourteen questions of the place it is at (the trait `SemanticSyntaxContext`: in a loop, in an async function, is this name
   declared `global` here, has it a binding in an enclosing function). It gives `return`, `yield` and `await` outside a function, `nonlocal` and
   `global` misused, names given twice, `__debug__`, patterns that hide the rest, future features and where they stand,
   walruses and annotations where neither may be, and `lazy` where it may not stand.
3. **Tabs and spaces** ([bug 0870](../bugs/fixed/0870-eess-py-judges-a-file-whose-tabs-and-spaces-python-refuses.md)), which neither has: Ruff compares an indentation by a tab of 2, CPython by a tab of 8 and by one of 1, and
   refuses where the two disagree. About fifteen lines over the tokens, as CPython's tokenizer does it.

What is left is a list, each a few lines over the tree with CPython's words: `break`, `continue` and `return` in an
`except*`; an `except:` that is not last; a wildcard or a name in an or-pattern that is not last; an f-string as a pattern; `__debug__` as an
argument's name; a starred expression alone, or in an f-string; `__classdict__` as a type parameter; a name used before its `nonlocal`, and
`nonlocal` of a type parameter; twenty blocks nested; a format spec nested three deep; and on 3.12 a default of `*Ts` or `**P`, and a comprehension
or a lambda in an annotation scope of a class. Two stay out by choice: `<>` under the joke feature, and a source that crashes 3.12's own
compiler (`SystemError`).

## The design

- **Refused in one place, in CPython's order.** `module()` in `src/lib.rs` already orders the tokenizer's limits, the parser's
  errors, the forms (`checks.rs`) and the escapes (`escapes.rs`). It gains the version's grammar, among the parser's errors by place, and
  after them, where the parse is clean, what CPython refuses later: the earliest of it.
- **The context is eess-py's own.** The fourteen questions are answered from `src/scopes.rs`, which already knows each scope's
  bindings as `symtable` does (tasks 17 to 19), and not from a second walk with its own idea of a scope. The spike had its own, and its one
  fault (`await` in a comprehension inside a generator expression) is the reason.
- **The words are CPython's**, by the kind of the error and not by Ruff's sentence, as the forms' and the escapes' are: a table from kind to words,
  held to the recorded cases by message, line and column.
- **What Ruff does not have is `checks.rs`'s**, in the list above, with task 5's three.
- **A false refusal is the risk**, not a false pass: a rule fails on a file that Python runs. So the wide comparison (no `eess-py
refuses, CPython reads`) is the gate of each part, beside the corpus's list, which only shrinks.

Three parts, each a pull request of a day or less: (a) the version's grammar, tabs, and 3.12's line break in a format spec, a patch of the lexer; (b) the
checker on eess-py's scopes, with [bug 0692](../bugs/fixed/0692-eess-py-accepts-an-unknown-future-feature-cpython-3-14-refuses.md) and most of
[bug 0694](../bugs/0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md); (c) the list.

**Not taken:** writing the compiler's errors ourselves from `symtable.c` and `codegen.c` (some forty kinds, of which Ruff has all but
the list, tested); asking the interpreter to compile each file (eess-py reads what it judges and runs none of it, and the engine starts no
process, [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)); and leaving a file that only the compiler refuses to the project's own run, as today, which
passes a file by rules that Python never runs.

## Decided

Accepted as designed, 2026-12-22: (a), then (b), then (c), each on a branch from the last.

- **(a)** takes [bug 0870](../bugs/fixed/0870-eess-py-judges-a-file-whose-tabs-and-spaces-python-refuses.md) (tabs and spaces) with it, and the line of a bracket never closed ([bug 0860](../bugs/0860-eess-py-names-a-syntax-error-in-its-parsers-words-and-line.md)) if that stays small.
- **(b)** answers the fourteen questions from `src/scopes.rs`. One that it cannot answer is added there and held to `symtable`; there is no second idea of a scope.
- **(c)** is the list, each in CPython's words. A form that costs more than it is worth stays a known difference with its owner.
- **The gate of each part:** no file of real code is refused that Python runs, and the known differences only shrink.
- **CPython's own tests become a recorded set**, `py-parse/cpython`, with CPython's licence, in (a), and not a step of the wide comparison. Measured as built: 284 KB of
  source, whose cases with four answers each are 2.7 MB of JSON (170 KB gzipped) and whose known differences 350 KB more (9 KB); the runner replays all eight sets in some four
  seconds, and every pull request is held to them. The wide comparison is run by hand and takes a quarter of an hour. The 2,095 sources that every version runs stay in the set:
  they are what shows a false refusal.

## Since the decision

- **The review of tasks 6 to 10** (pull request #407) found two things the three sets do not show. A name in a Unicode newer than the version's own, which Ruff's lexer reads by its
  own newest one, is in (a), as the table is recorded where the character names' is. A docstring that holds a surrogate, and an integer of more than 4,300 decimal digits, are in (c).
- **(a) is built.** A generator of sources, held to the four interpreters, found more than the sets did: what it found is in `py-parse/forms` and `py-parse/grammar`, and
  [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7 lists it. So (b) and (c) are held to a generator of their own beside the sets.
- **(b) is built in the walk of `src/scopes.rs`, and not by Ruff's checker**, a change of the design above, accepted the same day. The walk is CPython's symbol table
  already, name for name and scope for scope, and a count of the checker's 41 kinds of error decided it: 21 are that table's, met where the walk stands with the fact in
  hand; 1 is `future.c`'s, 1 the parser's (`lazy from __future__`) and 1 for Pythons before 3.11; and 17 are the code generator's, most of them a line or two, of which the checker places five
  otherwise than CPython (four of a pattern's, and the last instead of the first value returned from an async generator). Driving the checker takes a context of seventeen questions and a
  table from its kinds to CPython's words, together about as long as the checks they would replace, and a second walk. With it (b) takes from the list of (c) what is a line of the walk: `__classdict__` as a type parameter, a name
  used before its `nonlocal`, `nonlocal` of a type parameter, 3.12's comprehension or lambda in an annotation scope of a class, `__debug__` as an argument's name, a starred
  expression alone or in an f-string, an `except:` that is not last, and a wildcard or a name in an or-pattern that is not last.
- **The place of the errors in CPython's order** came with it: `future.c` first, the table as it is built, the declarations when the names are resolved, and the code last. Of two errors that the code
  generator finds, eess-py names the first in the source; CPython names the first its generator meets, which is not always that one (a value is made before its targets).
- **What needs the code generator's own state is not in (b)**, by the limit it was accepted with: the names a pattern has bound so far ("multiple assignments to name", "alternative patterns bind
  different names"), a mapping pattern's keys compared as values, and twenty blocks nested. [Bug 0694](../bugs/0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md) keeps them.
- **(c) is built**, what was left that is a plain line or two. A docstring with a surrogate and a format spec nested four deep stay known differences of the same bug, for what they cost and what they are worth.
- **The joke feature** has a record, [bug 0862](../bugs/0862-eess-py-reads-no-file-under-barry-as-flufl.md).

[Bug 0690](../bugs/0690-eess-py-judges-an-elif-chain-cpython-refuses-as-too-complex.md) (a chain of `elif` that
CPython finds too complex) is outside it, a count of CPython's own stack that no part above gives.
