# Bug 1127: the `Fix:` that takes a hidden folder out of the roots stops it from being judged

## Status

- **State:** Fixed — 2026-12-28, on `fix-eess-py-roots-are-said`, the branch that brought the words, before it was merged: the finding says no remedy of a folder that the walk reads only because it is named. Reproduced first on a wheel of that branch (Python 3.13), on an invented project.
- **Severity:** Medium. No verdict was wrong, and the run that followed said which folder it left out. But the `Fix:` of a red, done as it was written, turned a violation in that folder into a green, and did not say so: an agent does what a `Fix:` says. Never released in these words; eess-py 1.0.0 said to "leave the other folders that hold one out of the roots", of any folder.
- **Origin:** self-found · while finishing [bug 1080](./1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md) and [bug 1081](./1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md): each remedy a `Fix:` can name was done on a wheel, and this one takes files out of what is judged
- **Reported:** 2026-12-28

## Symptom

A hidden folder is not walked, but one that `script_dirs` or pytest's `pythonpath` names is a root, and a root is walked
whatever its marker is. So its files are judged because it is named. An import that turned on it said to take the name
away:

```
  Fix: Give the modules names of their own, or for `.ci` to be no root, take it out of `script_dirs`, where no script is run from it. No waiver applies to this.
```

Done, the folder was no longer read, and the violation in it went with the finding.

## Reproduction

In a new folder, with a wheel of that branch as it was at fda743031 installed in its environment:

```bash
mkdir -p catalog .ci tests
printf '[project]\nname = "library"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n\n[tool.pytest.ini_options]\ntestpaths = ["tests"]\n' > pyproject.toml
: > catalog/__init__.py
printf 'def of(book):\n    return book.title()\n' > catalog/titles.py
printf 'import sqlite3\n' > .ci/catalog.py
printf 'from catalog import titles\n' > tests/test_titles.py
cat > rules.py <<'RULES'
from eess_py import modules, modules_named, project

RULES = [
    modules(project(".", script_dirs=[".ci"])).should().not_import(modules_named("sqlite3"))
    .rule(id="no-database", because="nothing here uses a database"),
]
RULES
.venv/bin/eess check rules.py
```

Two findings, exit 1: the `import sqlite3` of `.ci/catalog.py`, and the import that turns on the roots, with the `Fix:`
above. With `script_dirs=[".ci"]` taken out, as it says: 0 failing, exit 0, and under the summary

```
  read 4 Python files under `…`; left out `.ci` (a hidden folder, 1 Python file)
```

The same with `pythonpath = [".ci"]` under `[tool.pytest.ini_options]` in the place of `script_dirs`, whose `Fix:` says to
take it out of `pythonpath`. A rule that selects `.ci/**` alone stays red: it examined zero units, and says that the walk
leaves the folder out.

## Root cause

The host words a remedy by where the root came from (`script_dirs` at `packages/py/src/eess_py/_roots.py:164`,
`pythonpath` at `packages/py/src/eess_py/_roots.py:866`), and knows nothing of the walk's markers. The engine knows them
(`leave_out`, `native/crates/eess-py-native/src/project.rs:530`; a folder the rule names outranks its marker, `Named` in
the same file) and said the host's words without asking (`turns_on_the_roots`,
`native/crates/eess-py-native/src/imports.rs:1069`).

## Fix

A remedy whose doing would leave the folder's files unread is not said, as none is of a folder that a `conftest.py` puts
on the path: a remedy that would make things worse is worse than none. "Give the modules names of their own" stays, and
the message still says why the folder is a root.

It is decided by the property, asked of the walk's own rule, with no list of names and no test for a leading dot
(`Project::read_as_named`, `native/crates/eess-py-native/src/project.rs:367`): with this folder's name gone and the others
kept, what does the walk decide of each folder on the way to it, of the folder, and of what lies in it (`Named::decide`
and `Named::beside_the_way`, the two the walk itself asks). So:

- `.ci`, `node_modules` and `.github/scripts` (the marker is of the folder over it) have no remedy;
- nor has `.ci` where `.ci/tools` is a root too: the walk would then pass through `.ci` and read nothing in it;
- `jobs` keeps its remedy, and so does a hidden folder with an `__init__.py`, which the walk reads without a name;
- the project's own folder is always read, whatever lies in it, a venv's marker among that.

It holds for whatever made the folder a root, pytest's prepend rule among them, for the engine asks nothing of the host's
words. The schema (`eess-py-root`), the host's `Root` and "Which folders an import is looked up in" in `docs/python.md`
say it.

## Verification

- [x] Red test written first, through `eess check`: `test_a_folder_that_is_read_only_as_it_is_named_is_never_said_to_be_taken_out` in `packages/py/tests/test_roots_said.py`, the project above with `.ci` and with `.github/scripts`, in `script_dirs` and on `pythonpath`: four red on a wheel of the branch without the change, green with it. The `Fix:` is "Give the modules names of their own" and no more, which done clears the finding and leaves the one of the `import sqlite3`.
- [x] A folder with no marker keeps its remedy, and done, what is wrong in it is still found: `test_a_folder_the_walk_reads_whether_it_is_named_or_not_keeps_its_remedy`, both ways of naming it, green before the change and after.
- [x] The engine alone: `what_would_leave_a_folder_unread_is_no_remedy` in `native/crates/eess-py-native/tests/rests.rs`, each case of the list above, the test red without the change; four rows of the sabotage matrix ("roots said: what leaves a folder's files unread said to be done", and one for each thing asked), each red.
- [x] The recorded cases do not move: a case's root has no remedy (`native/conformance/SCHEMA.md`).
- [x] The sentences that said the case say the new behaviour: `Root` in `packages/py/src/eess_py/_roots.py`, `eess-py-root` in `native/conformance/eess-plan-1.schema.json`, `docs/python.md`, `packages/py/README.md`, the changeset and [bug 1081](./1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md).

Deferred: none
