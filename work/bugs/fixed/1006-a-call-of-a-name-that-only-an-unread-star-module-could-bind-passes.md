# Bug 1006: a call of a name that only an unread `*` module could bind passes

## Status

- **State:** Fixed — 2026-12-26, with [bug 1000](./1000-a-name-from-a-module-that-does-not-parse-passes-once-the-file-is-left-out.md), whose root it shares: its first two rows (a module of the project that is not UTF-8, or does not parse) are a cause. Its third row (`from ghost_xyz import *`, no such package installed) is not built and stays the stated limit, decided by the coordinator on 2026-12-26 on the measurement below, against the brief that listed it as a false pass.
- **Severity:** High: a false pass on source as written. A forbidden call is not found, and nothing says that the rule could not judge it.
- **Origin:** self-found · the review of pull request #454 (the boundary of [ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)), its S6. It is older than that change: the engine before it answers the same.
- **Reported:** 2026-12-26
- **Scope:** eess-py: `not_call`, `not_read` and what else asks what a name is, where the rule selects the calling file and not the module that a `*` import names.

## Symptom

```python
# m.py: not UTF-8 (`# caf\xe9`), or one that does not parse (`def (:`)
# a.py
from m import *

getenv("X")
```

`calls(p).that().reside_in("a.py").should().not_call("os.getenv")` passes, with no finding and no cause. The same where `a.py` is
`from ghost_xyz import *` and no such package is installed.

| `m.py`                                                     | the rule selects | answer                                        |
| ---------------------------------------------------------- | ---------------- | --------------------------------------------- |
| `from os import getenv` (read)                             | `a.py`           | the finding                                   |
| `from os import getenv` and `__all__ = [n for n in dir()]` | `a.py`           | a cause: "a `*` import may bind `getenv`"     |
| not UTF-8                                                  | `a.py`           | **passes**                                    |
| does not parse                                             | `a.py`           | **passes**                                    |
| not installed (`from ghost_xyz import *`)                  | `a.py`           | **passes**                                    |
| not UTF-8, or does not parse                               | every file       | a cause: the unread file itself, as a subject |

## Root cause

Not looked for. A `*` import of a module whose `__all__` is put together says that it may bind the name; a `*` import of a module
that is not read, does not parse or is not found says nothing, though it may bind any name. The cause that such a file is as a
subject is said only where the rule selects it. [Bug 1001](../1001-a-name-an-import-binds-is-certain-under-a-later-star-of-a-module-nobody-finds.md)
is a neighbour (a name an import binds, under a later `*` of a module nobody finds).

## Fix

One change, at the walk of names, for this record and [bug 1000](./1000-a-name-from-a-module-that-does-not-parse-passes-once-the-file-is-left-out.md): a dotted name that lies in a source of the project that is found and not read is a gap, "`m`, which it comes from, is a module of the project that is not read", open for any name (`Lies::Unread`, `native/crates/eess-py-native/src/names/walk.rs`; `lies` in `native/conformance/record/py/names.py`). A `*` import of such a module gives the name as "perhaps `m.getenv`", so it reaches the same place.

The third row is not built. `from ghost_xyz import getenv; getenv("X")` is silent on purpose: the module's name settles that it is not `os.getenv`, and `docs/python.md` says "what a library hands on under a name of its own is not seen, whether it is installed or not". A `*` import that were a doubt would be stricter than the import that names the same thing. Tried all the same: over the corpus it gains no cause and no project changes.

Measured over the 314 projects with seven rules (`notCall os.getenv`, `notRead os.environ` among them): causes 530,227 before; the same with the gap open for the asked name only; 535,220 with it open for any name, which [bug 1000](./1000-a-name-from-a-module-that-does-not-parse-passes-once-the-file-is-left-out.md) needs. The 4,993 more are 4,927 places in 12 projects, each of which was red already by the finding on its unread file (362 files in 30 projects, most of them syntax that Python 3.13 does not read); findings that are no cause 157,209 before and after; no project goes from green to red. Ten places read: each is a name taken from a module of the project that does not parse.

A name that the importing file binds itself, under a `*` import of a module that is not read, is answered on the one path that a module which is read and binds the name has: "`run` is imported, and a `*` import of `m`, a module of the project that is not read, may bind it too". It is a cause wherever the binding stands, for the order of the statements is not read there. Two readings came before this one in the pull request, and both are gone. The first named `m` as where the name comes from, for every rule that asked about something else (the first review's blocker). The second passed the `*` by for a name that a statement after it binds, and so passed in silence a use that stands before that statement and a binding that reads the name itself (`fetch("X")` then `def fetch`, `fetch = fetch`), which are the unread module's in Python (the second review's blocker). Where Python has the later binding, the cause is a false doubt, the same one a module that is read gets: [bug 1011](../1011-a-name-bound-here-and-by-a-star-too-is-a-doubt-whatever-the-order.md).

Over the corpus this is the count above (535,220 causes; 4,927 places by rule, file and line, 4,993 by file, line and message; 12 projects, each red already), place for place: only the words of ten sentences differ, where a file binds the name itself under a `*` import of a module that is not read. No rule of any project changes between pass, cause and finding.

## Verification

- [x] Red first, through `.check()`: the two rows of a module that is not read, each a cause (`packages/py/tests/test_unread.py`, red on the base's wheel; `calls`, "a called name that only a `*` import of a module that does not parse could bind" and its neighbour for one that is not UTF-8).
- [x] The third row, a module nobody finds — dropped on purpose: the stated limit, pinned as one answer for both forms (`test_a_module_nobody_finds_hands_on_nothing_by_a_star_as_by_its_name`, and the two recorded rules "… of a module nobody finds").
- [x] Still the finding where `m.py` is read, and no cause for a name that `a.py` binds itself after the `*` (`calls`, "a called name that the file imports itself after a `*` import of a module that does not parse"); `calls`, "names the file binds itself after a `*` import of a module that does not parse", a cause by the shared path, with its neighbours for before the `*`, for one way only and for a use before the binding; `test_unread.py`, ten forms, each beside the same file over a module that is read).
- [x] The count over the 314 projects of the corpus, before and after: under the fix section.
