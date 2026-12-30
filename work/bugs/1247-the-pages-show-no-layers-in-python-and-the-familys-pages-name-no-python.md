# Bug 1247: eess-py's page shows no rule for layers, folders that stay apart or names, and the family's own pages do not name Python

## Status

- **State:** Draft
- **Severity:** Low. Documentation: what the pages leave out can be written today, and an adopter has to find that out.
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

Read on this branch, 2026-12-30.

**1. The three rules a TypeScript project writes first have no example in Python.** eess-ts has a word or a preset for layers
(`layeredArchitecture`), for sibling folders that do not import each other (`strictBoundaries`) and for names (`haveNameMatching`). eess-py has none of
the three words, and `docs/python.md` (1,404 lines) does not say so and does not show what to write. Each can be written; this file runs on
eess-py 1.1.2 (`eess` 1.2.0, `eess-binding` 1.4.0, from PyPI, Python 3.13), five rules, and goes red where it should:

```python
from itertools import permutations
from eess_py import project, modules, functions, files, define_predicate, not_

p = project(root=".")
LAYERS = ["app/api/**", "app/domain/**", "app/infra/**"]  # each may import those after it
APART = ["app/orders/**", "app/billing/**"]
lower = define_predicate("are named in lower case", lambda f: f.name.islower())


def folder(glob):
    return modules(p).that().reside_in(glob).should()


RULES = [
    *(folder(inner).not_import(files(*LAYERS[:at])).rule(id=f"layer-{at}", because="…") for at, inner in enumerate(LAYERS) if at),
    *(folder(a).not_import(files(b)).rule(id=f"{a}-apart-from-{b}", because="…") for a, b in permutations(APART, 2)),
    functions(p).that().satisfy(not_(lower)).should().not_exist().rule(id="names", because="…"),
]
```

The names are of functions alone: `satisfy()` is on no other subject yet, and there is no subject for classes
([proposal 045](../proposals/045-py-a-class-is-a-subject-of-its-own.md)).

**2. The family's pages speak of TypeScript alone.** `docs/index.md`, `docs/what-is-eess.md`, `docs/what-to-check.md`, `docs/presets.md`,
`docs/standard-rules.md`, `docs/getting-started.md`, `docs/agent-integration.md`, `docs/architecture.md` and `docs/core-concepts.md` hold neither
"Python" nor "eess-py". The dialect is found by the sidebar (`docs/.vitepress/config.ts:92`) and by one row of the `README.md`. A reader who
starts at the front page learns nothing of it.

**3. What a silent handler is differs between the two, and one page of two says so.** eess-ts's `noSilentCatch()` asks that the caught error
is used (`docs/standard-rules.md:171`), so `catch (e) { log('failed') }` is a finding; eess-py's `not_be_silent()` is content with any call.
`docs/python.md:481` says it. `docs/standard-rules.md` does not, so a project that holds both languages by one decision learns it from the
Python side alone.

## Root cause

The Python page was written as a page of its own, for the set of rules the first release was built for ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), and the pages before it
were not read again when a second language came. Neighbours: [bug 0982](./0982-words-a-python-author-reads-that-no-test-holds.md) (words of TypeScript's in what a Python
author reads) and [bug 1117](./1117-the-pages-on-main-describe-what-the-released-python-packages-do-not-have.md) (which version a page is about).

## Fix

- `docs/python.md` gets a section with the three rules above, each with a file that breaks it, run by the page's own test as its other examples are;
- `docs/index.md`, `docs/what-is-eess.md` and `docs/getting-started.md` name the Python dialect and link to its page; the pages that are eess-ts's
  alone (`docs/presets.md`, `docs/standard-rules.md`) say so in their first lines;
- `docs/standard-rules.md` says beside `noSilentCatch` what eess-py's word means.

A word or a preset for layers in eess-py is not asked here: it would be a proposal, once rules repeat it.

## Verification

- [ ] The new examples are run by the test that runs the page's others (`packages/py/tests/test_docs.py`), each red on its planted file and green without it.
- [ ] A search for "Python" finds the dialect named on the three pages.

Deferred: none
