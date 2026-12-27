# Bug 1011: a name bound here and by a `*` import too is a doubt, whatever the order of the statements

## Status

- **State:** Draft. It starts as a measurement.
- **Severity:** Medium: a false doubt, a cause where Python settles the answer. No false pass: it is not owed before the release.
- **Origin:** self-found · the two reviews of pull request #466 ([bug 1006](./fixed/1006-a-call-of-a-name-that-only-an-unread-star-module-could-bind-passes.md)), which put a `*` import of a module that is not read on this same path. It is older: the path answers so for a module that is read.
- **Reported:** 2026-12-26
- **Scope:** eess-py: `not_call`, `not_read` and what else asks what a name is, in a file that binds the name itself and takes a `*` import of a module that binds it too, or of a module of the project that is not read.

## Symptom

```python
# m.py
from os import getenv as run

# a.py
from m import *
from safe import run

run("X")
```

Python binds `run` to `safe.run`: the later statement wins. `calls(p).that().reside_in("a.py").should().not_call("os.getenv")`
fails with "what `run()` calls is not known: `run` is imported, and a `*` import binds it too". Where `m.py` does not parse the
same holds for every name that `a.py` binds itself, with "… a `*` import of `m`, a module of the project that is not read, may
bind it too".

Rule `not_call("os.getenv")` over `a.py`, which starts `from m import *`; `m` binds the name to `os.getenv`, or is not read:

| `a.py` after the `*`                                            | Python         | eess-py                    |
| --------------------------------------------------------------- | -------------- | -------------------------- |
| `from safe import run` / `run("X")`                             | `safe.run`     | a cause: **a false doubt** |
| `import safe` / `safe.getenv("X")`                              | `safe`'s       | a cause: **a false doubt** |
| `import json as j` / `j.getenv("X")`                            | `json`'s       | a cause: **a false doubt** |
| `def go(x): ...` / `go("X")`                                    | the function   | a cause: **a false doubt** |
| a class, or an assignment, and its use after it                 | the file's own | a cause: **a false doubt** |
| `from safe import run` / `from m import *` / `run("X")`         | `m`'s          | a cause, rightly           |
| `fetch("X")` / `def fetch(x): ...`                              | `m`'s          | a cause, rightly           |
| `fetch = fetch` / `fetch("X")`                                  | `m`'s          | a cause, rightly           |
| `def f(): return fetch("X")` / `f()` / `from safe import fetch` | `m`'s          | a cause, rightly           |

(The first five are the first review's rows Q1, Q3, Q4, Q5 and D3; the last three are the second's T1, T19 and T4, with T2, T3,
T20, T21 and T29 beside them.) A second `*` import, of a module that is read and binds the name, after one of a module that is not
read, is a doubt too, though Python settles it for the second (T13).

The same holds for a name that an import binds and an assignment gives something else, with no `*` at all: `import m as k`, then
`k = None`, then `k.fetch("X")` is the finding, though Python has `None` there; and a name given what a call that imports by name
returns says the same, for it takes the import's path ([bug 1009](./fixed/1009-what-a-call-that-imports-by-name-returns-is-not-followed.md);
the review of pull request #470, its rows B3, B7 and B2). A false red of the same kind: the order of the statements is not read.

## Root cause

`of_a_read` (`native/crates/eess-py-native/src/names/ways.rs`) adds what the `*` imports give beside the file's own binding, for
an import as a way that counts against it and for another binding as a doubted way, and says why: "Which of the two it is turns on
their order, which is not read." The reference evaluator does the same. A first attempt to read the order for a module that is
not read (a statement of the body after the `*` binds the name) was a silent pass for a use before that statement and for a
binding that reads the name itself, and was taken out again: the answer needs where the use stands, not only where the binding does.

## What a measurement must show

- How many places of the corpus it would settle: names bound by the file itself after its last `*` import, used after the
  binding, in the module's own body (a use inside a function is after nothing, unless nothing calls it before).
- Which recorded answers of modules that are read would move, for the path is theirs first.
- The shapes that must stay a cause, each as a recorded rule before the reading changes: the rows marked "rightly" above.

## Verification

- [ ] The count over the 314 projects, with ten places read
- [ ] Red first, through `.check()`: the five false doubts, nothing; the rows marked "rightly", a cause still
