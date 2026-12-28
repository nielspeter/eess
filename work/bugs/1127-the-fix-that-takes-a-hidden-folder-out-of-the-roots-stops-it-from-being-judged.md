# Bug 1127: the `Fix:` that takes a hidden folder out of the roots stops it from being judged

## Status

- **State:** Draft. Reproduced on a wheel of the branch `fix-eess-py-roots-are-said` (Python 3.13), on an invented project, 2026-12-28; the cause read at the sources. No red test written.
- **Severity:** Low. The finding is right, red and unsuppressable, and the run that follows says which folder it left out and how many Python files it holds. But an author who does what the `Fix:` says turns a violation in that folder into a green, and the `Fix:` does not say so. Met nowhere: it takes a hidden folder that the author named, with a module of the name of one of the project's own.
- **Origin:** self-found · while finishing [bug 1080](./fixed/1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md) and [bug 1081](./fixed/1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md): each remedy a `Fix:` can name was done on a wheel, and this one takes files out of what is judged
- **Reported:** 2026-12-28

## Symptom

A hidden folder is not walked, but one that `script_dirs` or pytest's `pythonpath` names is a root, and a root is walked
whatever its marker is. So its files are judged because it is named. An import that turns on it says to take the name
away:

```
  Fix: Give the modules names of their own, or for `.ci` to be no root, take it out of `script_dirs`, where no script is run from it. No waiver applies to this.
```

Done, the folder is no longer read, and the violation in it goes with the finding.

## Reproduction

In a new folder, with a wheel of that branch installed in its environment:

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

The host words a remedy by where the root came from (`packages/py/src/eess_py/_roots.py:164`,
`packages/py/src/eess_py/_roots.py:866`), and knows nothing of the walk's markers. The engine knows them (`leave_out`,
`native/crates/eess-py-native/src/project.rs:517`; a named folder outranks its marker, `Named` in the same file) and
says the host's words without asking (`turns_on_the_roots`, `native/crates/eess-py-native/src/imports.rs:1069`).

## Fix

Not built; the direction only. The engine says no remedy of a root whose folder, or one on the way to it, the walk would
leave out by its marker were it not named, as the host says none of a folder that a `conftest.py` puts on the path: a
remedy that would make things worse is worse than none. "Give the modules names of their own" stays. The marker is asked
of the walk's own function, never of a second list in the host.

## Verification

- [ ] Red test written first, through `eess check`: the `Fix:` of the project above, with `.ci` in `script_dirs` and then on `pythonpath`, is "Give the modules names of their own" and no more.
- [ ] A folder with no marker keeps its remedy.
- [ ] The sentences that say the case go with it: `Root` in `packages/py/src/eess_py/_roots.py`, `eess-py-root` in `native/conformance/eess-plan-1.schema.json`, and "Which folders an import is looked up in" in `docs/python.md`, where what is left to say is that such a folder is read because it is named.

Deferred: none
