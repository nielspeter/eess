# Bug 1008: a module of the project with no source is passed over

## Status

- **State:** Draft. A kept limit that `docs/python.md` states; whether it should be a doubt is not decided, and needs a count that the corpus cannot give.
- **Severity:** Medium: a false pass on a name that the project's own module binds, where the module is compiled. The same answer as for a library, which is a stated limit.
- **Origin:** self-found · the review of pull request #466 (its S1, cases E1 to E7), with [bug 1000](./fixed/1000-a-name-from-a-module-that-does-not-parse-passes-once-the-file-is-left-out.md), which made a source that is not read a doubt and left this as it was.
- **Reported:** 2026-12-26
- **Scope:** eess-py: `not_call`, `not_read`, `have_decorator` and what else asks what a name is, where the name comes from an extension module in the project's own tree.

## Symptom

```python
# ext.cpython-313-x86_64-linux-gnu.so, or ext.abi3.so, in the project's tree

# a.py
from ext import getenv

getenv("X")
```

`calls(p).that().reside_in("a.py").should().not_call("os.getenv")` passes, with no finding and no cause.

| the project holds                                                                                                                           | `a.py`                                   | answer                     |
| ------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------- | -------------------------- |
| `ext.cpython-313-x86_64-linux-gnu.so` (E1)                                                                                                  | `from ext import getenv` / `getenv("X")` | **passes**                 |
| the same (E2)                                                                                                                               | `from ext import *` / `getenv("X")`      | **passes**                 |
| the library and `ext.pyi` beside it (E3)                                                                                                    | by name                                  | **passes**                 |
| `ext.abi3.so` (E4)                                                                                                                          | by name                                  | **passes**                 |
| the library in a package (E6)                                                                                                               | `from pkg.ext import getenv`             | **passes**                 |
| the library and an `ext.py` that does not parse (E7)                                                                                        | by name                                  | a cause: `ext` is not read |
| `ext.py` that does not parse, alone ([bug 1000](./fixed/1000-a-name-from-a-module-that-does-not-parse-passes-once-the-file-is-left-out.md)) | by name                                  | a cause: `ext` is not read |

A file with only a `.pyc` (E5) is not found at all, and passes as a library's name does.

## Root cause

Not a defect of one line: a decision. `Lies::Unread` (`native/crates/eess-py-native/src/names/walk.rs`) is given for a source of the
project that is found and has no facts, a `.py`. A module with no source has nothing that could be read, as a library's has not, and
is passed over as a library is. A project that builds a compiled helper in place (Cython, maturin, a C extension) and runs the rules
in that tree meets it. By [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) a subject that cannot be judged
says so, which would make it a cause.

## What a decision needs

The 314 projects of the corpus are sources, and none holds a built library, so the corpus cannot say what the doubt costs. Wanted: a
count over projects that are installed or built in place, of the names that come from a compiled module of the project's own, and of
the projects that go from green to red for it. A stub beside the library (`ext.pyi`) may say what it binds; whether that is read
belongs to the same decision.

## Verification

- [ ] The count over projects with built libraries, before a decision
- [ ] Red first, through `.check()`: the rows above that pass, should the decision be a doubt
