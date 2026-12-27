# Bug 1009: what a call that imports by name returns is not followed

## Status

- **State:** Fixed — 2026-12-27, for a name that an assignment gives what such a call returns. The call used in its own expression is [bug 1012](./1012-a-call-that-imports-by-name-used-in-its-own-expression-passes.md).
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

- **Which calls.** The facts say, of a read and of the module, the calls of a dotted name whose value assignments give the name
  (`held`, and `held_alone` where nothing else gives it what no name says), by CPython's `ast` in the oracle. Every such call,
  whatever its callee is spelled.
- **Which function.** Asked where the name is read, as the rules of imports ask it of the same call (`imports::importing`): through
  `as` (`from importlib import import_module as im`), through an assignment (`load = importlib.import_module`) and through what a
  module of the project hands on. There is one way of knowing that a call is `import_module`, not two. A function of the file's
  own by that name is none.
- **Written out.** The call writes all that Python reads the module from, as [ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 7 has it for the import.
- **Beside another call's value.** A name that is given such a call and another call's value too is the module, as a name that an
  import binds and a call gives a value is (`k = f()`, `import m as k`): the finding in both orders, for the order of statements is
  not read there either ([bug 1011](../1011-a-name-bound-here-and-by-a-star-too-is-a-doubt-whatever-the-order.md) is of that
  kind). The held form never says less than its statement.

Two such calls of different modules for one name are not told apart, and say so ("`k` is assigned `json` and `m`"). Names that
turn on each other (`a = b.import_module("m")`, `b = a.import_module("m")`) are not followed.

**Not followed, pinned by tests and by the listed limits of the `calls` set, which Python runs:** a module that a function returns
or that a list holds (the stated limit of `docs/python.md`), and a relative name whose package is computed, of which the rules of
imports say "not known". **Not followed by this fix:** the call used in its own expression (`__import__("os").system()`), which is
[bug 1012](./1012-a-call-that-imports-by-name-used-in-its-own-expression-passes.md), a false pass that is next.

The first form of this fix took only calls whose callee's last name is `import_module` or `__import__`, and followed a name only
where no other call gave it a value. The review of pull request #470 found the function under another name silent
(`from importlib import import_module as im`), though the rules of imports find the same call, and the second a false pass in one
order of the statements. Both are gone.

Measured over the 314 projects with seven rules: 776 names of the corpus are given such a call with a written name, in 56
projects. Against the base, 149 places gained by file, line and message, each a cause and none a finding (the rules ask for `os.getenv`, `os.environ` and the like, which none of these modules is), in 14 projects; nothing lost; no rule of any project changes between pass, cause and finding. Twelve read: each is a name taken from a module that the call names and that is not found here, where the project bears its name or holds its package: what the import statement says there too.

## Verification

- [x] The count over the 314 projects of the corpus, with twelve places read: above.
- [x] Red first, through `.check()`: `packages/py/tests/test_held_module.py`, the review's five forms among them (four a finding
      or a cause, the one-line form pinned as [bug 1012](./1012-a-call-that-imports-by-name-used-in-its-own-expression-passes.md)).
- [x] By Python's own run: `calls`, `runs/held.py` and `runs/takes_held.py`, where the recorder has Python run each call and read
      and compares what it is with what the evaluator names; the two limits are listed there and nothing else is missed.
- [x] The facts by CPython: `py-facts`, `inputs/held_calls.py`, on Python 3.12 to 3.15.
