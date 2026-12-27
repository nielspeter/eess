# Bug 1009: what a call that imports by name returns is not followed

## Status

- **State:** Draft. Reproduced on the base and on the head of pull request #466, not designed.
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
([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), clause 7): `importlib.import_module("m")` imports
`m`. The names walk does not: what the call returns is a value like any other, and a name that is given it is followed nowhere.

## What would close it

A name that is assigned what a call by a name written out returns is the module the call imports, as `import m as k` binds it
(`__import__("a.b")` returns `a`, with a `fromlist` the module itself). It starts as a count over the corpus: how many names are given
such a call, and what the reading finds there.

## Verification

- [ ] The count over the 314 projects of the corpus, with ten places read
- [ ] Red first, through `.check()`: the case above, the finding
