# Bug 1080: `eess check` never names the roots eess-py derived, nor why

## Status

- **State:** Draft. Reproduced on eess-py 1.0.0 as released (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.13), on an invented project; the code read at the release's sources. No red test written.
- **Severity:** Medium. No verdict is wrong: the findings are red and nothing suppresses them. An honesty gap between a stated claim and its mechanism: [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 2 says "Each root carries its reason, and a run that explains itself prints them", and no run prints a root or a reason. In the trial (its figure, not one verified here) 135 findings had this one cause, and their author could not learn it from the report.
- **Origin:** inbound · the trial of eess-py 1.0.0 on a second Python adopter, 2026-12-28, by an agent acting as its first outside user; every claim verified here on an invented project
- **Reported:** 2026-12-28

## Symptom

A project whose tests are run as `pytest tests`, which no file says, with a script in another folder whose name ends in
`_test`:

```
catalog/__init__.py
catalog/titles.py        def of(book): …
jobs/catalog.py          a script, run as `python jobs/catalog.py`
jobs/load_test.py        a script too, no pytest test
tests/test_titles.py     from catalog import titles
pyproject.toml           [project] only: no pytest configuration
```

eess-py reads the project as a bare `pytest` would collect it, takes `jobs/load_test.py` for a test file
(`PYTHON_FILES`, `packages/py/src/eess_py/_roots.py:131`), and derives `jobs` as a root by pytest's prepend rule. The
script `jobs/catalog.py` then stands beside the package `catalog`, and a rule over `tests/**` cannot be judged:

```
  what `from catalog import titles` imports is not known: it is `catalog/titles.py` or `jobs/catalog.py` (which binds no `titles`), by which root comes first
  tests/test_titles.py:1 — test_titles
…
✗ eess — 2 rules across 1 file · 2 of 2 rules failing · 2 violations (141ms)
  read 6 Python files under `…/a`
  imports resolved as Python 3.13 does, with the packages in `.venv/lib/python3.13/site-packages`: every module the files import is found (2)
  the rule that looked at least: `tests/print-nothing`, 1 of the 18 calls, in 1 of the 6 Python files read
```

The author named no root. Nothing in the report says that `jobs` is one, or why. The finding says "by which root comes
first" of roots the reader has never been shown. `--format json` holds the same three notes and no root.

The reason exists and answers the question in one line. It is reached only through a method no document names:

```
>>> project(".").roots()
Roots(shared=(Root(path='.', reason='the project folder: nothing installs the project, so it runs from here (`python -m`)'),),
      runs=(Run(folder='.', reason="the project's tests: one run of pytest from its folder", mode='prepend',
                roots=(Root(path='jobs', reason="pytest's prepend rule, run from `.`: the first folder up from `jobs/load_test.py` without `__init__.py`"),
                       Root(path='tests', reason="pytest's prepend rule, run from `.`: the first folder up from `tests/test_titles.py` without `__init__.py`"))),), …)
```

With `[tool.pytest.ini_options] testpaths = ["tests"]` in `pyproject.toml` the root `jobs` is not derived and both rules
pass. That pytest's collection is one of the things the roots are derived from, and that `testpaths` is how a project
says what pytest collects, is said only in the docstring of `packages/py/src/eess_py/_roots.py`. The README says imports
are looked up "in the folders the project's own configuration gives" (`packages/py/README.md:94`) and no more;
`docs/python.md` names `script_dirs` and nothing of what is derived.

## Reproduction

In a new folder, with eess-py 1.0.0 installed in its environment (`uv venv && uv pip install eess-py==1.0.0`):

```bash
mkdir -p catalog jobs tests
printf '[project]\nname = "library"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n' > pyproject.toml
: > catalog/__init__.py
printf 'def of(book):\n    return book.title()\n' > catalog/titles.py
printf 'print("rebuilt")\n' > jobs/catalog.py
printf 'print("fast")\n' > jobs/load_test.py
printf 'from catalog import titles\n\n\ndef test_title():\n    assert titles.of("emma") == "Emma"\n' > tests/test_titles.py
cat > rules.py <<'EOF'
from eess_py import calls, modules, modules_named, project

p = project(".")
RULES = [
    modules(p).that().reside_in("tests/**").should().not_import(modules_named("sqlite3"))
    .rule(id="tests/no-database", because="the tests use no database"),
    calls(p).that().reside_in("tests/**").should().not_call("print")
    .rule(id="tests/print-nothing", because="the tests print nothing"),
]
EOF
.venv/bin/eess check rules.py
```

Two findings, exit 1, and the summary above (run again as written here, in a new folder, on 2026-12-28; the six files
read are the five made here and `rules.py`). No line of the output holds `jobs` as a root or the word "prepend".

## Root cause

The reasons are derived, sent, and then read by nothing that reports.

- The host derives each root with its reason (`Root`, `packages/py/src/eess_py/_roots.py:68`) and sends both in every
  rule's request: the shared roots at `packages/py/src/eess_py/_runtime.py:196`, each run's reason and roots at
  `packages/py/src/eess_py/_runtime.py:213`.
- The engine keeps the reason beside the path (`Root`, `native/crates/eess-py-native/src/resolve.rs:68`). It writes it in
  two refusals only: a root that is no folder, and a root that lies under the project by another path
  (`native/crates/eess-py-native/src/project.rs:821`, `native/crates/eess-py-native/src/project.rs:834`).
- What a verdict rests on is said in the notes under the summary (`native/crates/eess-py-native/src/judge/rests.rs`):
  what the walk read and left out (`walked`, `native/crates/eess-py-native/src/judge/rests.rs:60`), and the environment
  (`environment`, `native/crates/eess-py-native/src/judge/rests.rs:252`). None of them names a root.
- The finding that turns on the roots names the two files and not the roots they lie under
  (`turns_on_the_roots`, `native/crates/eess-py-native/src/imports.rs:1036`).

[Plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) recorded the same of its tasks 50
and 51 on 2026-12-18: a statement "is said only in the roots' reasons, which a green run does not print". A red run does
not print them either.

## Fix

Not built; the direction only.

- A run says its roots as it says its environment: a note under the summary that names each root that is not the
  project's folder with its reason, in the notes' own mechanism (`eess_kernel::notes`), so that `--format json` holds it
  too. How many roots a note lists before it counts the rest is the notes' existing question (a workspace of many
  members has many).
- A finding that turns on which root comes first names the roots, each with its reason, or points at that note.
- The documents say what the roots are derived from: `packages/py/README.md` and `docs/python.md` name pytest's
  collection and its prepend rule, and `testpaths` as the project's own way to say what pytest collects.

What an author can do about a derived root from the rule file is not this bug: it is
[proposal 038](../proposals/038-py-the-rule-file-says-which-folders-are-on-the-path-of-which-files.md). The `Fix:` line
of the finding is [bug 1081](./1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md).

## Verification

- [ ] Red test written first: `eess check` over the project above (or its recorded case) says the root `jobs` and its reason; red today, for no line of the output holds either.
- [ ] `--format json` holds the same.
- [ ] `packages/py/README.md` and `docs/python.md` say that pytest's collection gives roots and that `testpaths` bounds it.
- [ ] [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s Enforcement row for clause 2 names what checks that a run prints the reasons.

Deferred: none
