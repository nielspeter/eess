# Proposal 038 — py: the rule file says which folders are on the path of which files

**State:** Draft — filed 2026-12-28, not reviewed. Surveyed: `project()`'s four options and what the roots are derived from. Each ask measured on eess-py 1.0.0 on invented projects; no design spiked.
**Priority:** Medium — a missing capability that cost an adopter one rule of fourteen (dropped: it could not be judged) and two test files left out of another. No false green: each case is a finding that nothing waives, or a file the author left out by name.
**Origin:** inbound · the trial of eess-py 1.0.0 on a second Python adopter, 2026-12-28, by an agent acting as its first outside user; each ask verified here on an invented project.
**Affects:** `eess-py` (`project()` and its roots, `packages/py/src/eess_py/_roots.py`); what a rule's request says of roots and runs ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 2). Nothing in the kernel.

## Problem

What an import means turns on the folders on `sys.path`, and those differ by how a file is run: a test under pytest, a
script by `python folder/script.py`, a module of the installed project. eess-py derives the folders from the project's
configuration and takes one statement from the author, `script_dirs`, a list for the whole project. Three things an
author knew about their project could not be said with it:

1. **"That folder is no root."** A folder became a root because one script in it has a name pytest would collect
   (`…_test.py`). The project never runs pytest there. Nothing in a rule file takes a derived root away.
2. **"This folder is on the path of its own scripts, and comes after what the script puts first."** A script that puts
   the project's folder first on its own path (`sys.path.insert(0, …)`) and then imports a package whose name a sibling
   script bears. Python finds the package. eess-py does not read a path edit, sees two candidates, and cannot judge any
   rule that selects the script.
3. **"For these test files, that folder is on the path too."** A test that appends a folder of scripts to `sys.path`
   and imports one. `script_dirs` would say it, for every file of the project and not for these.

In each, what Python does is not in doubt to a person who reads the file. eess-py is right not to guess it
([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md): what the data cannot show is declined
by name). What is missing is a way for the author to state it, as `script_dirs` and `runs=` state what no file shows.

## Evidence

Measured 2026-12-28 on eess-py 1.0.0 (from PyPI, Python 3.13).

**Ask 1.** The project of [bug 1080](../bugs/1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md):
`jobs/load_test.py` makes `jobs` a root, `jobs/catalog.py` then stands beside the package `catalog`, and two rules over
`tests/**` are not judged. Tried from the rule file: `project(".", ignore=["jobs/catalog.py"])`, which changes nothing
(the file is still on the disk). What cleared it was outside the rule file: `[tool.pytest.ini_options]
testpaths = ["tests"]` in `pyproject.toml`. That line changes what a bare `pytest` collects for everyone who works on
the project, to suit a tool that was being tried; the trial's agent could not run the project's tests to see what it
moved. The finding's `Fix:` names a remedy that does not exist
([bug 1081](../bugs/1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md)).

**Ask 2.** The same project with `testpaths` set, and one more script:

```python
# jobs/report.py, run as `python jobs/report.py`
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from catalog import titles  # the package: prints "Emma"
```

```python
p = project(".", script_dirs=["jobs"])
modules(p).that().reside_in("jobs/**").should().not_import(files("jobs/load_test.py"))
```

```
  what `from catalog import titles` imports is not known: it is `catalog/titles.py` or `jobs/catalog.py` (which binds no `titles`), by which root comes first
  jobs/report.py:6 — report
```

`python3 jobs/report.py` prints `Emma`. The rule must select `jobs/**`, so `jobs` must be a root, and then the import is
not known; nothing waives it. Neither candidate is the file the rule forbids. In the trial this was 41 findings, and the
rule, about one script that is no longer used, was dropped.

What is already so, seen in the same session: a script in a folder named in `script_dirs` is judged with its own folder
first. With `script_dirs=["trials/first", "trials/second"]`, each holding a `scale.py` and a `run.py` that imports it,
a call in `trials/second/run.py` was found as a call of `trials/second/scale.py`'s function. So "each script folder is
the path of its own files" holds for the scripts themselves. The other half was not looked into: the same run judged a
test file's `import scale` as that folder's module too, where pytest would find none, and said of the rule's target
that it names nothing by the first folder's module. Those two readings are recorded here as seen, on one invented
project, and are no finding of this proposal.

**Ask 3.** A test that appends `trials` to `sys.path` and imports `tidy` from it:

```
  what `tidy.rebuild()` calls is not known: it comes from `tidy`, and `tidy` is neither a module of the project nor installed in this environment, though the project's `trials/tidy.py` bears the name
  Fix: … or, if the program runs with `trials` on its path, add project(script_dirs=["trials"]). No waiver applies to this.
```

The message is right and names the file. The `Fix:` works where the folder clashes with nothing. In the trial it
clashed (ask 2's shape), and the two test files were left out of a rule over the tests with `do_not_reside_in`, so that
rule says nothing of them.

The survey: `project(root, script_dirs=, ignore=, runs=)` is the whole of what an author states
(`packages/py/src/eess_py/_builder.py:552`). `script_dirs` adds a root for the whole project; `runs=` says how a
workspace's members run their tests; `ignore` leaves files out of what rules see and not out of what Python would find.
The roots' module says what it will not derive, "a `conftest.py`'s own `sys.path` edits" and "arguments given to pytest
on a command line" among them (`packages/py/src/eess_py/_roots.py`), and that "no file shows how CI runs pytest". Each
run of pytest already has roots of its own in the request, and a file is judged with the roots of the run that holds it:
the engine has the notion of "these roots for these files".

## Proposed API

Three shapes to argue with, one for each ask; none is designed.

1. `project(".", tests=["tests"])`, or `not_roots=["jobs"]`: the author says what pytest is run on, as `runs=` says how
   a workspace runs it. Stated, never inferred; refused where the project's own configuration contradicts it, as `runs=`
   is.
2. `script_dirs=[{"folder": "jobs", "after": ["."]}]`, or a second option: for the scripts of this folder, these
   folders come first.
3. `path_of={"tests/test_tidy.py": ["trials"]}`: for these files, these folders are on the path too.

One option that does all three ("for the files this glob matches, the path is these folders in this order") may be the
smaller design.

## Alternatives considered

- **Read the path edit.** `sys.path.insert(0, str(Path(__file__).resolve().parents[1]))` is one of a handful of forms
  authors write. Reading it is reading what a program does as it runs, which
  [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) declines; a form read wrongly is a false
  pass, where an option stated wrongly is the author's statement.
- **Change the project:** rename the script, add `testpaths`. Both worked in the trial and both are good advice. A tool
  that can be adopted only after the project is changed for it is adopted less; and `testpaths` is not the tool's to
  ask for.
- **Leave the files out** (`do_not_reside_in`, `ignore`): what was done. The rule then says nothing of them, silently
  to a reader of the green.
- **Judge what both orders agree on.** In ask 2 neither candidate is the forbidden file. Whether a rule of
  `not_import(files(…))` may pass where every order of the roots imports something else, or nothing, is a question of
  the engine's and not of this option; it is an open question below.

## Acceptance criteria

- **Ask 1:** with the statement, the project of [bug 1080](../bugs/1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md) is judged and both rules pass; a forbidden import planted in
  `tests/test_titles.py` is found. Break class: the statement takes away a root that a file of the selection needs,
  and an import that then resolves nowhere passes: it must be "not known", as today.
- **Ask 2:** with the statement, `jobs/report.py`'s import is the package, and a rule that forbids the package finds
  it. Break class: the order is applied to files outside the folder.
- **Ask 3:** with the statement, the test's call is followed into `trials/tidy.py`, and no other file sees `trials`.
- **A statement that is not true of the disk is a finding:** a folder that is not there, a glob that matches no file,
  a statement that changes no file's path (stale), each fails the rule that rests on it and is not waived, as
  `.expect_missing()` expires. Break class: a statement that outlives the file it was written for and silently widens
  what resolves.
- **The run says it:** every stated path is in the report beside the derived roots
  ([bug 1080](../bugs/1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md)), so a green that rests on a
  statement shows the statement.

## Open questions

- One option or three. And whether it belongs on `project()` (it changes what every rule sees) or on a rule.
- Is ask 1 an option at all, or is it enough that the run names the derived root and its reason
  ([bug 1080](../bugs/1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md)) and the `Fix:` names
  `testpaths` ([bug 1081](../bugs/1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md))?
  The trial's author would have been served by the two bugs alone.
- May a rule pass where the orders of the roots differ and no order breaks it (ask 2's last alternative)? That would
  remove most of ask 2 without an option, and is a change to what "not known" means.
- A statement is the author's word about how the program runs. `runs=` is refused only where files prove it wrong. What
  proves a path statement wrong?

## Scope

What an author can state about the import path. Not: reading path edits from source; `PYTHONPATH`; a `conftest.py`'s
edits; the words of today's findings (the two bugs).
