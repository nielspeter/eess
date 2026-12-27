# Spike 0693: how eess-py proves what a name resolves to

Run 2026-12-13, about an hour, after the reviews of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 17–19 found task 19 failing open
(the testing and architecture reviews of 2026-12-13). It brings back the design task 19 is rebuilt on; the
owner said go ("yes - do spike if you need"). The decisions below are the building agent's, under the
owner's delegation of technical choices, and each is overrulable.

## The question

Task 19 resolved each call's and reference's dotted name through the binding in scope. The reviews found
it failing open in two ways, both measured:

- A name an import and something else both bind (`os = None` after `import os`; `import ujson as json`
  with `json = None` under `except ImportError`) was answered "not the import", so rule 4 would miss a
  real `os.getenv`.
- A list, set or dict comprehension's variable was marked bound in the scope around it even where that
  scope already had the name (`[os for os in paths]` then `os.getenv("X")` resolved to nothing).

And the recorded answers could not catch either: the recorder resolved names by the same rules as
eess-py-native, so a shared mistake was recorded as CPython's answer (type parameters read as builtins,
a class variable read in a class-level comprehension, `global` with an import). What does CPython itself
answer for each name, and what does eess-py do with names that answer leaves open?

## Measured

**The bytecode is CPython's answer for each name.** `compile()` (never run) and `dis` give, for each
name the code reads or binds, an instruction at the name's own line and column, in a code object:

| the code                                             | the instruction                  | what it says                                           |
| ---------------------------------------------------- | -------------------------------- | ------------------------------------------------------ |
| `os` in `[os for os in paths]`                       | `LOAD_FAST` in `<module>`        | the comprehension's own local                          |
| `os` read after it, at module level                  | `LOAD_NAME` in `<module>`        | the module's name, not the comprehension's             |
| `T` in a generic function's body                     | `LOAD_DEREF` in `g`              | a closure over the type-parameter scope, not a builtin |
| a class variable read in a class-level comprehension | `LOAD_GLOBAL` in `C`             | a global lookup: the class's names are not seen        |
| `np` after `global np; import numpy as np`           | `STORE_GLOBAL` in `f`            | the module's `np`, bound by the import in `f`          |
| a function's local read by a nested function         | `LOAD_DEREF` / `STORE_DEREF`     | a cell                                                 |
| an annotation from 3.14                              | an instruction in `__annotate__` | read in the compiler's annotation scope                |

Recorded on CPython 3.12.15, 3.13.16, 3.14.8 and 3.15.0. Two limits, both bounded:

- From 3.13 the compiler fuses two neighbouring local loads into one instruction (`LOAD_FAST_LOAD_FAST`,
  `LOAD_FAST_BORROW_LOAD_FAST_BORROW` on 3.15) at the first name's place; the second name has no
  instruction of its own. Both are plain locals of the same code object, so the second is recorded as
  that, placed by the fused instruction that names it.
- Code the compiler removes (`if False:`, after a `return`, a dead arm of a conditional) has no
  instructions: those names have no answer. The recorder lists them (`removed`) and their lookup is
  not compared; eess-py-native does not model what the compiler removes, and answers the lookup the
  code would have.

**The family's precedent** (eess-ts-native's `global_name`, `src/reader.rs`): a chain whose root provably
binds something local names no global, and is not declined; a root bound in a way the reader cannot
follow keeps its chain as written.

## Decided

1. **The oracle of resolution is the bytecode.** The recorder records, for each call's and reference's
   first name, how CPython looks it up: `fast` (a plain local), `cell` and `free` (a cell the code
   owns, a closure), `global`, `name` (a module's or a class's dictionary), and the two a class's
   annotation and type-parameter scopes use, `class_or_global` and `class_or_free`; `null` where
   the compiler compiles nothing. eess-py-native computes the same from
   its scopes. The `symtable` projection (tasks 17 and 18) stays the oracle of each scope's names.
2. **Comprehensions merge as CPython merges them.** A list, set or dict comprehension's names join the
   scope around it only where that scope has no entry for the name, decided when the scope's walk is done.
3. **A name an import and something else both bind is read as the import** (fail-closed: a rule over the
   import still matches), as eess-ts keeps the chain of a binding it cannot follow. No decline. A
   class's names fall back to the scope around while the class has not bound them (`LOAD_NAME`),
   so a name a class binds otherwise is read as the import that scope makes.
4. **A method's first parameter is provably local:** `self.session.get` names nothing, without a
   decline, as eess-ts does. `instance-attribute` is withdrawn; it declined a quarter to a third of the
   calls of the standard-library files the architecture review measured. [Plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 19 row is
   amended to say so.
5. **A name no scope binds keeps its chain as written**, as eess-ts's does: whether it is a builtin is the
   rule's to judge, against the interpreter's names the host hands over ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 1), in section D.
6. **An import under `global` binds the module's name:** the module's table only declares it, and the
   import is read from the function that runs it.
7. **The declines that stay:** `star-import` (no scope binds the name and the module has a `*` import),
   `imported-twice` (imports from different places), and `relative-import`, which section C resolves (task
   24).

What the reviews found besides is fixed with the rebuild: `from __future__ import annotations` (on 3.12
and 3.13 those annotations are in no scope's table at all, measured), a walrus in a generator
expression, a `__class__` the code writes, a class's private names (`symtable` holds `__x` in a class
`C` as `_C__x`, and so does the compiled code), the surviving mutants, the reach check (scopes and
lookups, per version), the plan's and [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s leftover 3.14 claims, `__lazy_modules__` (task 38's),
and the call's span (task 43's). Compile-time errors `ast.parse` accepts (a walrus in a class's
comprehension, `import *` in a function, a comprehension in a class's annotation scope on 3.12, a
misplaced `lazy` import) are recorded as each version's error, and eess-py-native not refusing them is
[bug 0694](../bugs/0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md).

## Built

Task 19 rebuilt on it the same day. The compiler's rules, read from CPython's `symtable.c`, `compile.c`
and `codegen.c` at v3.12.15, v3.13.16, v3.14.8 and v3.15.0, are the same on the four versions for
inlining (`inline_comprehension`, `TweakInlinedComprehensionScopes`) and for lookups (`nameop`). 160
facts comparisons agree with CPython but the 9 known, and a one-off matrix of 37 sabotage rows went red.
CPython 3.12.15 raises a `SystemError` compiling a lambda over `__class__` in a class's comprehension,
so no case holds one.

The re-reviews of the rebuild (2026-12-13) found no design fault, and three narrow shapes still failing
open in both the engine and the recorder, so no case could see them: a class's fallback read only an
import there (decision 3 now reads whatever that scope answers but a local: a `*` import's decline, an
unbound name), an import under `nonlocal` (decision 6's twin: it binds the function the name is
`nonlocal` to), and annotations under `from __future__ import annotations` on 3.14 and 3.15, which
CPython enters in no scope's table either. They found the recorder's half drifting too, and fixed in it:
a lookup is the innermost code's where two codes hold one at a name's place (from 3.13 the code around
loads a name it closes a lazy scope over there), a fused load is keyed by its code, a closure's binding
is searched in the compiler's own scopes inside a function, and a class body's `global` imports are
read. Each resolution now carries `bound` and the indices of the imports that bind it, for tasks 24 and 39. The sabotage matrix is committed (`native/crates/eess-py-native/tests/sabotage.py`): 52 rows, each
red, in about a minute; 184 facts comparisons agree but the 9 known.
