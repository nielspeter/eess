"""A run says which folders the project's modules are imported from, and why each is one (ADR-026 clause 2; bugs 1080 and
1081): a folder nobody named may be one, by what a bare `pytest` would collect there, and an import that is then one file or
another says the two roots and why each is one. What it says to do is done here, and the finding is gone; what would undo a root
it never says, for that is right or wrong by how the code is run, which eess-py does not know (bug 1127)."""

from __future__ import annotations

import json
import pathlib
import subprocess
import sys
import textwrap

import eess_binding
import pytest

PREPEND = "pytest's prepend rule, run from `.`, for `{}`: the first folder up from it without `__init__.py`"
#: What a run's note says of such a root: its reason up to the first `: `.
SHORT = "pytest's prepend rule, run from `.`, for `{}`"
#: The page that says what undoes a root, and when that is wrong: named by the finding that turns on the roots, and by no run without it.
PAGE = "https://github.com/NielsPeter/eess/blob/main/docs/python.md#which-folders-an-import-is-looked-up-in"
#: The one thing such a finding says to do, with that page.
FIX = f"Give the modules names of their own. {PAGE} says what undoes a root, and when not to. No waiver applies to this."
NOTHING_INSTALLS = "the project folder: nothing installs the project, so it runs from here (`python -m`)"
RULES = '''
    from eess_py import calls, modules, modules_named, project

    p = project(".")
    RULES = [
        modules(p).that().reside_in("tests/**").should().not_import(modules_named("sqlite3"))
        .rule(id="tests/no-database", because="the tests use no database"),
        calls(p).that().reside_in("tests/**").should().not_call("print")
        .rule(id="tests/print-nothing", because="the tests print nothing"),
    ]
'''


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


def written(folder: pathlib.Path, files: dict[str, str]) -> None:
    for name, text in files.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")


@pytest.fixture
def library_project(tmp_path: pathlib.Path) -> pathlib.Path:
    """The project of bug 1080: its tests are run as `pytest tests`, which no file says, and a script in another folder
    has a name a bare `pytest` would collect, beside a script of the name of the project's package."""
    files = {
        "pyproject.toml": '[project]\nname = "library"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n',
        "catalog/__init__.py": "",
        "catalog/titles.py": "def of(book):\n    return book.title()\n",
        "jobs/catalog.py": 'print("rebuilt")\n',
        "jobs/load_test.py": 'print("fast")\n',
        "tests/test_titles.py": 'from catalog import titles\n\n\ndef test_title():\n    assert titles.of("emma") == "Emma"\n',
        "rules.py": textwrap.dedent(RULES),
    }
    written(tmp_path, files)
    return tmp_path


def check(project: pathlib.Path, how: str = "terminal") -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-m", "eess", "check", "--format", how, "rules.py"], cwd=project, capture_output=True, text=True)


def roots_said(report: str) -> str:
    """The line of a report that says the roots."""
    [said] = [line for line in report.splitlines() if line.startswith("  the project's modules are imported from ")]
    return said


def fixes_of(report: str) -> set[str]:
    """What the findings of the imports that turn on the roots say to do."""
    return {line.removeprefix("  Fix: ") for line in report.splitlines() if line.startswith("  Fix: Give the modules")}


def test_a_run_names_the_root_a_bare_pytest_gives_and_why(library_project: pathlib.Path) -> None:
    ran = check(library_project)
    assert ran.returncode == 1, ran.stderr
    jobs = PREPEND.format("jobs/load_test.py")
    assert roots_said(ran.stderr) == (
        "  the project's modules are imported from 3 folders (its roots): `.` (the project folder), "
        f"`jobs` ({SHORT.format('jobs/load_test.py')}), `tests` ({SHORT.format('tests/test_titles.py')})"
    )
    # The finding that turns on which of them comes first names the two it is about, each with why it is a root.
    message = (
        "  what `from catalog import titles` imports is not known: it is `catalog/titles.py` or `jobs/catalog.py` (which binds no "
        f"`titles`), by which root comes first: `.` ({NOTHING_INSTALLS}) or `jobs` ({jobs})"
    )
    assert message in ran.stderr.splitlines(), ran.stderr
    assert fixes_of(ran.stderr) == {FIX}


def test_a_report_for_a_program_holds_the_roots_too(library_project: pathlib.Path) -> None:
    ran = check(library_project, "json")
    document = json.loads(ran.stdout)
    [said] = [note for note in document["notes"] if note["text"].startswith("the project's modules are imported from ")]
    assert said == {"text": roots_said(check(library_project).stderr).strip(), "warns": False}
    [finding] = [found for found in document["violations"] if found["ruleId"] == "tests/no-database"]
    assert f"`jobs` ({PREPEND.format('jobs/load_test.py')})" in finding["message"], finding
    assert finding["suggestion"] == FIX


def test_what_the_finding_says_to_do_clears_it_and_a_green_says_its_roots_too(library_project: pathlib.Path) -> None:
    (library_project / "jobs/catalog.py").rename(library_project / "jobs/rebuild.py")
    ran = check(library_project)
    assert ran.returncode == 0, ran.stderr
    assert "`jobs` (pytest's prepend rule, run from `.`" in roots_said(ran.stderr), ran.stderr
    assert "https://" not in ran.stderr, ran.stderr


@pytest.mark.parametrize(
    ("folder", "script_dirs", "pythonpath", "why"),
    [
        pytest.param("jobs", [], [], PREPEND.format("jobs/load_test.py"), id="a script that is run, beside the module it imports"),
        pytest.param(".ci", [".ci"], [], "named in `script_dirs`: a folder scripts are run from", id="a hidden folder in script_dirs"),
        pytest.param(".ci", [], [".ci"], "pytest's `pythonpath` in `pyproject.toml`", id="a hidden folder on pythonpath"),
        pytest.param("jobs", ["jobs"], [], f"named in `script_dirs`: a folder scripts are run from, and {PREPEND.format('jobs/load_test.py')}", id="a root for two reasons"),
    ],
)
def test_a_finding_says_why_a_folder_is_a_root_and_never_how_to_undo_it(tmp_path: pathlib.Path, folder: str, script_dirs: list[str], pythonpath: list[str], why: str) -> None:
    """A script opens a database through the module beside it. In each of these to undo the root was a green, and the script still
    did: its own folder is first on its path whatever pytest collects (the reviews of #504), and a hidden folder is read only
    because it is named (bug 1127)."""
    files = {
        "pyproject.toml": f'[project]\nname = "library"\nversion = "0"\n\n[tool.pytest.ini_options]\npythonpath = {json.dumps(pythonpath)}\n',
        "catalog/__init__.py": "connect = print\n",
        "tests/test_it.py": "def test_it(): ...\n",
        f"{folder}/catalog.py": "from sqlite3 import connect\n",
        f"{folder}/load_test.py": "from catalog import connect\n\nconnect('books')\n",
        "rules.py": textwrap.dedent(f"""
            from eess_py import calls, files, modules, project

            p, script = project(".", script_dirs={script_dirs}), "{folder}/load_test.py"
            RULES = [
                calls(p).that().reside_in(script).should().not_call("sqlite3.connect").rule(id="no-database", because="none is used"),
                modules(p).that().reside_in(script).should().not_import(files("{folder}/*.py")).rule(id="alone", because="a script stands alone"),
            ]
        """),
    }
    written(tmp_path, files)
    ran = check(tmp_path)
    assert ran.returncode == 1 and "2 of 2 rules failing" in ran.stderr, ran.stderr
    assert f"by which root comes first: `.` ({NOTHING_INSTALLS}) or `{folder}` ({why})" in ran.stderr, ran.stderr
    assert fixes_of(ran.stderr) == {FIX}
    for undoing in ("no root", "testpaths", "does not collect", "take it out", "out of the roots", "project(root="):
        assert undoing not in ran.stderr, ran.stderr
    # Done, what the script does is known, and it is what the rules forbid.
    (tmp_path / folder / "catalog.py").rename(tmp_path / folder / "rebuild.py")
    (tmp_path / folder / "load_test.py").write_text("from rebuild import connect\n\nconnect('books')\n", encoding="utf-8")
    ran = check(tmp_path)
    assert ran.returncode == 1 and "2 of 2 rules failing" in ran.stderr and "not known" not in ran.stderr and PAGE not in ran.stderr, ran.stderr


def test_too_many_roots_to_try_are_never_undone_by_setting_the_project_to_one(tmp_path: pathlib.Path) -> None:
    """Three names, each held by two roots (bug 1138). Done as the finding once said, the project set to `r0`, the run was a green,
    while Python, with the folders on its path in the order the rule file gives, imports `sqlite3` by that line."""
    files = {
        "pyproject.toml": '[project]\nname = "many"\nversion = "0"\n',
        "r0/m0.py": "def f(): ...\n", "r1/m0.py": "from m1 import *\n",
        "r2/m1.py": "def f(): ...\n", "r3/m1.py": "from m2 import *\n",
        "r4/m2.py": "def f(): ...\n", "r5/m2.py": "import sqlite3 as f\n",
        "r0/u.py": "from m0 import f\n\nprint(f.__name__)\n",
        "rules.py": textwrap.dedent("""
            from eess_py import modules, modules_named, project

            p = project(".", script_dirs=["r1", "r3", "r5", "r0", "r2", "r4"])
            RULES = [modules(p).that().reside_in("**/u.py").should().not_import(modules_named("sqlite3")).rule(id="no-database", because="none is used")]
        """),
    }
    written(tmp_path, files)
    ran = check(tmp_path)
    assert ran.returncode == 1 and "too many roots hold modules of one name to try every order of them" in ran.stderr, ran.stderr
    assert "  Fix: Give the modules names of their own. No waiver applies to this." in ran.stderr.splitlines(), ran.stderr
    assert "project(root=" not in ran.stderr, ran.stderr
    # Done, the import is of the one module that has its name.
    (tmp_path / "r0/m0.py").rename(tmp_path / "r0/own.py")
    (tmp_path / "r0/u.py").write_text("from own import f\n\nprint(f.__name__)\n", encoding="utf-8")
    assert check(tmp_path).returncode == 0


def test_a_file_no_order_of_the_roots_loads_is_never_judged_by_setting_the_project_to_its_folder(tmp_path: pathlib.Path) -> None:
    """A package of one root hides the folder of its name in another (bug 1138). Done as the finding once said, the project set to
    `services/a`, the other folder was no longer read, and the import in it that breaks the rule was a green."""
    files = {
        "pyproject.toml": '[project]\nname = "shades"\nversion = "0"\n',
        "services/a/shade/x.py": "from . import y\n",
        "services/a/shade/y.py": "n = 1\n",
        "services/b/shade/__init__.py": "",
        "services/b/shade/store.py": "import sqlite3\n",
        "rules.py": textwrap.dedent("""
            from eess_py import modules, modules_named, project

            p = project(".", script_dirs=["services/a", "services/b"])
            RULES = [modules(p).should().not_import(modules_named("sqlite3")).rule(id="no-database", because="none is used")]
        """),
    }
    written(tmp_path, files)
    ran = check(tmp_path)
    assert ran.returncode == 1 and "no order of the roots loads this file as the module it is" in ran.stderr, ran.stderr
    assert "  Fix: Give its package a name of its own. No waiver applies to this." in ran.stderr.splitlines(), ran.stderr
    assert "project(root=" not in ran.stderr, ran.stderr
    # Done, that finding is gone and the one of what is wrong stays.
    (tmp_path / "services/a/shade").rename(tmp_path / "services/a/tint")
    ran = check(tmp_path)
    assert ran.returncode == 1 and "1 violation " in ran.stderr and "  services/b/shade/store.py:1 " in ran.stderr, ran.stderr
