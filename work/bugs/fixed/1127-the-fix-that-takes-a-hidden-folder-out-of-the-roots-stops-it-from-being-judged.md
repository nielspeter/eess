# Bug 1127: the `Fix:` that takes a hidden folder out of the roots stops it from being judged

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-py-roots-are-said`, the branch that brought the words, before it was merged: the finding no longer says how to undo a root, of any folder. Reproduced first on a wheel of that branch (Python 3.13), on an invented project.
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

The host worded a remedy by where the root came from, `script_dirs` or `pythonpath`, and knew nothing of what else the name
did: a folder the rule names outranks the marker that would leave it out (`Named`,
`native/crates/eess-py-native/src/project.rs`), so to take the name away is also to stop reading the folder.

## Fix

First mended by a condition: the engine asked the walk whether it would read the folder without its name, and said no remedy
where it would not. The next review then found a script beside the module it imports, where another of the remedies did the
same harm for another reason ([bug 1081](./1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md), "Fix"). The conditions
were cut, and the remedies with them: whether it is right to undo a root depends on how the code is run, which eess-py does
not know. The finding says which roots, why each is one, and "Give the modules names of their own", which is right however
that is. The question to the walk went with them.

That a hidden folder is read only because it is named is said where undoing a root is: in the table of "Which folders an
import is looked up in", `docs/python.md`, under when it is wrong.

## Verification

- [x] The two reproductions above, `.ci` in `script_dirs` and `.ci` on `pythonpath`, are cases of `test_a_finding_says_why_a_folder_is_a_root_and_never_how_to_undo_it` in `packages/py/tests/test_roots_said.py`, through `eess check`: the `Fix:` is "Give the modules names of their own" and the page that has the rest, nothing in the report says to take a name away, and what the `Fix:` does say, done, leaves the violation in the folder found. The same was seen red first on a wheel of the branch before either mend.
- [x] The words come back in no other finding of the kind: the row "roots said: a finding says to undo a root" of the sabotage matrix, red in the engine's tests.

Deferred: none
