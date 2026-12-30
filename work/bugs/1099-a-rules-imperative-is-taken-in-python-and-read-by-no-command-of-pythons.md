# Bug 1099: a rule's `imperative` is taken in Python and read by no command of Python's

## Status

- **State:** Draft. Measured 2026-12-28 on eess-py 1.0.0 as released (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.13) and on a wheel of `eess-py-next` at 7d4440781, on an invented project. No red test written.
- **Severity:** Low. No verdict changes: the word is carried and shown nowhere. The builder's own `help()` says it is "the line an agent is told", and in Python nothing tells it.
- **Origin:** self-found · writing the pages for [bug 1090](./fixed/1090-six-things-the-python-pages-do-not-say-or-say-wrongly.md), item 1, which asked where `imperative` is read
- **Reported:** 2026-12-28

## Symptom

`.rule()` takes five words in Python (`packages/core/python/src/eess/_builder.py:85`): `id`, `because`, `suggestion`,
`docs` and `imperative`. Its docstring says of the fifth: "The line an agent is told, such as
`Do not import the database in the domain`". A rule given one is judged as before, and the text is in no report:

```
$ eess check rules.py --format terminal   # Why:, Fix: and Docs: lines, no line of the imperative
$ eess check rules.py --format json       # each finding has because, suggestion, docs; no imperative
$ eess check rules.py --format github     # the annotation ends "Fix: …. Docs: …"
$ eess explain rules.py
Error: Unknown command "explain". Use --help for usage.
```

In TypeScript the word is read by `eess-ts explain --format agent`, which prints each rule's `imperative` as a block for
an agent's standing instructions (`docs/agent-integration.md`). Python's `eess` has two commands, `check` and
`baseline`, and no `explain`.

## Reproduction

```python
# rules.py
from eess_py import modules, modules_named, project

RULES = [
    modules(project(".")).that().reside_in("lending/**")
    .should().not_import(modules_named("sqlite3"))
    .rule(id="db/one-driver", because="one module owns the database", imperative="Do not import sqlite3 outside lending/db.py"),
]
```

With a `lending/desk.py` that holds `import sqlite3`: run the four commands above, and look for the imperative's text.

Added 2026-12-30, on eess-py 1.1.2 (`eess` 1.2.0, from PyPI): the same. `eess explain rules.py` answers `Error: Unknown command "explain"`, and the help lists `check` and
`baseline`. Beside it, `eess-ts explain rules.ts --format agent` (`@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, from npm)) writes the block an agent reads, with each rule's words. The block's own first
lines have a fault, which is [bug 1243](./1243-an-eess-ts-finding-on-a-function-a-module-or-a-call-shows-no-code-and-no-fix.md)'s.

## Root cause

The builders of every host are generated from one description of each dialect
([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)), so Python's `.rule()` takes what TypeScript's
takes. The command that reads `imperative` is eess-ts's own, and was not written for Python's `eess`.

## Fix

Not built, and not decided. Two ways: Python's `eess` gains an `explain` (a feature, which goes through a proposal), or
the docstring says that no command of Python's reads the word yet. Until one of them, the pages say it:
`packages/py/README.md` ("What a rule is made of") and `docs/python.md` ("A set to start from").

## Verification

- [ ] A rule's `imperative` is shown by a command of Python's, or `help()` of `.rule()` says that none shows it.

Deferred: none
