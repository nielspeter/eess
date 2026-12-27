# Bug 1009: what a call that imports by name returns is not followed

## Status

- **State:** Fixed — 2026-12-27, for a name that a plain assignment gives what such a call returns. What is handed on, returned, stored or used on the call's own line stays the stated limit (`docs/python.md`), pinned.
- **Severity:** High by the board's scale: a false pass on source as written. A forbidden call is not found, and nothing says that the rule could not judge it.
- **Origin:** self-found · the review of pull request #466 (its case W24). It is older than that change.
- **Reported:** 2026-12-26
- **Scope:** eess-py: `not_call`, `not_read` and what else asks what a name is, where the name is given what `importlib.import_module` or `__import__` returns.

## Symptom

```python
# m.py
from os import getenv as fetch

# a.py
import importlib

k = importlib.import_module("m")
k.fetch("X")
```

`calls(p).that().reside_in("a.py").should().not_call("os.getenv")` passes, with no finding and no cause. With `import m as k` in place
of the call it is the finding.

It has nothing to do with whether `m.py` is read. The second review of pull request #466 ran five forms, each silent: the one above;
the same with an `m.py` that does not parse; `k = __import__("m")`; `importlib.import_module("m").fetch("X")` on one line; and
`k = importlib.import_module("os")` / `k.getenv("X")`, which names no module of the project at all.

## Root cause

Not looked for. The rules of imports read a call whose name is written out as the import it writes
([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), clause 7): `importlib.import_module("m")` imports
`m`. The names walk does not: what the call returns is a value like any other, and a name that is given it is followed nowhere.

## What would close it

A name that is assigned what a call by a name written out returns is the module the call imports, as `import m as k` binds it
(`__import__("a.b")` returns `a`, with a `fromlist` the module itself). It starts as a count over the corpus: how many names are given
such a call, and what the reading finds there.

## Fix

A name that assignments give what `importlib.import_module` or `__import__` returns is the module, as the import statement that
binds the name to the same would make it: `import m as k` for `importlib.import_module("m")` and for `__import__("m", fromlist=[…])`,
`import a.b` for `__import__("a.b")`, which returns `a`. The names walk makes that statement and goes on as for any import
(`imports::held_import`, asked in `Reading::of_a_read` and `of_the_module`, `native/crates/eess-py-native/src/names/ways.rs`; `held`
in `native/conformance/record/py/rules.py`), so a module that is not read, not found or found twice is said as it is for an import.

It holds where three things do, and the name is what a call gives, as before, where one does not:

- every assignment that gives the name what no name says is such a call. The facts say which (`held`, of a read and of the
  module, by CPython's `ast` in the oracle): a call whose callee's last name is `import_module` or `__import__`. A name that is
  given another call's value too, a tuple or a parameter's value is not followed;
- each of those calls is that function for certain, asked as the rules of imports ask it, so one of the file's own by that name is none;
- each writes out all that Python reads the module from, as [ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 7 has it for the import.

Two such calls of different modules for one name are not told apart, and say so ("`k` is assigned `json` and `m`"). Names that
turn on each other (`a = b.import_module("m")`, `b = a.import_module("m")`) are not followed.

**The stated limit, pinned by tests and by the recorded limits of the `calls` set, which Python runs:** the call used on its own
line (`importlib.import_module("m").fetch()`), the function handed on first (`load = importlib.import_module`), a module that a
function returns or a list holds, a name given two such calls of which one does not write the name out, and a name given another
call's value too. The last is a false pass in one order of the
statements (`k = f()`, then `k = importlib.import_module("m")`, then `k.fetch()`): the order of assignments is not read for any name.

Measured over the 314 projects with seven rules: 776 names of the corpus are given such a call with a written name, in 56
projects. Against the base, 146 places gained, each a cause and none a finding (the rules ask for `os.getenv`, `os.environ` and
the like, which none of these modules is), in 13 projects; nothing lost; no rule of any project changes between pass, cause and
finding. Twelve read: each is a name taken from a module that the call names and that is not installed here, where a file of the
project bears its name: what `import zmq as k` says there too.

## Verification

- [x] The count over the 314 projects of the corpus, with twelve places read: above.
- [x] Red first, through `.check()`: `packages/py/tests/test_held_module.py`, the review's five forms among them (four a finding
      or a cause, the one-line form the pinned limit).
- [x] By Python's own run: `calls`, `runs/held.py` and `runs/takes_held.py`, where the recorder has Python run each call and read
      and compares what it is with what the evaluator names; the four limits are listed there and nothing else is missed.
- [x] The facts by CPython: `py-facts`, `inputs/held_calls.py`, on Python 3.12 to 3.15.
