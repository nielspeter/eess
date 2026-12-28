"""A run says which folders the project's modules are imported from, and why each is one (ADR-026 clause 2; bugs 1080 and
1081): a folder nobody named may be one, by what a bare `pytest` would collect there, and an import that is then one file or
another says the two roots, why each is one, and what makes one of them no root. Each thing it says to do is done here, and
the finding is gone."""

from __future__ import annotations

import json
import pathlib
import subprocess
import sys
import textwrap

import eess_binding
import pytest

from eess_py import _roots

PREPEND = "pytest's prepend rule, run from `.`: the first folder up from `{}` without `__init__.py`"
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
    for name, text in files.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    return tmp_path


def check(project: pathlib.Path, how: str = "terminal") -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-m", "eess", "check", "--format", how, "rules.py"], cwd=project, capture_output=True, text=True)


def roots_said(report: str) -> str:
    """The line of a report that says the roots."""
    [said] = [line for line in report.splitlines() if line.startswith("  the project's modules are imported from ")]
    return said


def fix_of(report: str) -> str:
    """What the finding of the import says to do."""
    [fix] = [line for line in report.splitlines() if line.startswith("  Fix: Give the modules names of their own")]
    return fix


def test_a_run_names_the_root_a_bare_pytest_gives_and_why(library_project: pathlib.Path) -> None:
    ran = check(library_project)
    assert ran.returncode == 1, ran.stderr
    jobs, tests = PREPEND.format("jobs/load_test.py"), PREPEND.format("tests/test_titles.py")
    assert roots_said(ran.stderr) == (
        f"  the project's modules are imported from 3 folders (its roots): `.` ({NOTHING_INSTALLS}), `jobs` ({jobs}), `tests` ({tests})"
    )
    # The finding that turns on which of them comes first names the two it is about, each with why it is a root.
    message = (
        "  what `from catalog import titles` imports is not known: it is `catalog/titles.py` or `jobs/catalog.py` (which binds no "
        f"`titles`), by which root comes first: `.` ({NOTHING_INSTALLS}) or `jobs` ({jobs})"
    )
    assert message in ran.stderr.splitlines(), ran.stderr
    # What it says to do is what makes `jobs` no root; nothing of a rule file leaves a root out, and it names no such thing.
    assert fix_of(ran.stderr) == (
        "  Fix: Give the modules names of their own, or for `jobs` to be no root, name the folders pytest collects from in `testpaths` "
        "(`[tool.pytest.ini_options]` in `pyproject.toml`), or give `jobs/load_test.py` a name pytest does not collect. "
        "No waiver applies to this."
    )
    assert "out of the roots" not in ran.stderr and "project(root=" not in ran.stderr, ran.stderr


def test_a_report_for_a_program_holds_the_roots_too(library_project: pathlib.Path) -> None:
    ran = check(library_project, "json")
    document = json.loads(ran.stdout)
    [said] = [note for note in document["notes"] if note["text"].startswith("the project's modules are imported from ")]
    assert said == {"text": roots_said(check(library_project).stderr).strip(), "warns": False}
    [finding] = [found for found in document["violations"] if found["ruleId"] == "tests/no-database"]
    assert f"`jobs` ({PREPEND.format('jobs/load_test.py')})" in finding["message"], finding
    assert "for `jobs` to be no root, name the folders pytest collects from in `testpaths`" in finding["suggestion"], finding


def test_a_green_says_its_roots_as_a_red_does(library_project: pathlib.Path) -> None:
    (library_project / "jobs/catalog.py").rename(library_project / "jobs/rebuild.py")
    ran = check(library_project)
    assert ran.returncode == 0, ran.stderr
    assert "`jobs` (pytest's prepend rule, run from `.`" in roots_said(ran.stderr), ran.stderr


def says_testpaths(project: pathlib.Path) -> None:
    with (project / "pyproject.toml").open("a", encoding="utf-8") as manifest:
        manifest.write('\n[tool.pytest.ini_options]\ntestpaths = ["tests"]\n')


def renames_the_file(project: pathlib.Path) -> None:
    (project / "jobs/load_test.py").rename(project / "jobs/load.py")


def names_of_their_own(project: pathlib.Path) -> None:
    (project / "jobs/catalog.py").rename(project / "jobs/rebuild.py")


@pytest.mark.parametrize("done", [says_testpaths, renames_the_file, names_of_their_own])
def test_what_the_finding_says_to_do_clears_it(library_project: pathlib.Path, done: object) -> None:
    assert check(library_project).returncode == 1
    assert callable(done)
    done(library_project)
    ran = check(library_project)
    assert ran.returncode == 0, ran.stderr
    if done is not names_of_their_own:
        assert "`jobs`" not in roots_said(ran.stderr), ran.stderr


def test_a_configuration_pytest_has_is_the_one_named(library_project: pathlib.Path) -> None:
    """Where pytest reads a configuration, `testpaths` is said of that file: one written elsewhere would not be read."""
    (library_project / "pytest.ini").write_text("[pytest]\naddopts = -q\n", encoding="utf-8")
    ran = check(library_project)
    assert "name the folders pytest collects from in `testpaths` (`pytest.ini`), or give" in fix_of(ran.stderr), ran.stderr
    (library_project / "pytest.ini").write_text("[pytest]\naddopts = -q\ntestpaths = tests\n", encoding="utf-8")
    assert check(library_project).returncode == 0


def test_several_files_that_make_a_folder_a_root_are_counted(library_project: pathlib.Path) -> None:
    """Giving one of them another name would leave the folder a root: all of them are what makes it one."""
    (library_project / "jobs/test_more.py").write_text("", encoding="utf-8")
    ran = check(library_project)
    files = "give the 2 files pytest collects for it (`jobs/load_test.py` and 1 more) names it does not collect"
    assert fix_of(ran.stderr).endswith(f", or {files}. No waiver applies to this."), ran.stderr
    (library_project / "jobs/load_test.py").rename(library_project / "jobs/load.py")
    assert check(library_project).returncode == 1
    (library_project / "jobs/test_more.py").rename(library_project / "jobs/more.py")
    assert check(library_project).returncode == 0


def test_a_folder_the_caller_named_is_taken_out_where_it_was_named(library_project: pathlib.Path) -> None:
    """`script_dirs` adds a root, and is the one option that takes that root away again."""
    says_testpaths(library_project)
    rules = library_project / "rules.py"
    rules.write_text(rules.read_text(encoding="utf-8").replace('project(".")', 'project(".", script_dirs=["jobs"])'), encoding="utf-8")
    ran = check(library_project)
    assert ran.returncode == 1, ran.stderr
    assert "`jobs` (given: a folder scripts are run from (`script_dirs`))" in roots_said(ran.stderr), ran.stderr
    assert fix_of(ran.stderr) == (
        "  Fix: Give the modules names of their own, or for `jobs` to be no root, take it out of `script_dirs`. No waiver applies to this."
    )
    rules.write_text(rules.read_text(encoding="utf-8").replace(', script_dirs=["jobs"]', ""), encoding="utf-8")
    assert check(library_project).returncode == 0


def test_a_folder_on_pytests_pythonpath_is_taken_out_there(library_project: pathlib.Path) -> None:
    ini = library_project / "pytest.ini"
    ini.write_text("[pytest]\ntestpaths = tests\npythonpath = jobs\n", encoding="utf-8")
    ran = check(library_project)
    assert ran.returncode == 1, ran.stderr
    assert "`jobs` (pytest's `pythonpath` in `pytest.ini`)" in roots_said(ran.stderr), ran.stderr
    assert fix_of(ran.stderr) == (
        "  Fix: Give the modules names of their own, or for `jobs` to be no root, take it out of `pythonpath` in `pytest.ini`. "
        "No waiver applies to this."
    )
    ini.write_text("[pytest]\ntestpaths = tests\n", encoding="utf-8")
    assert check(library_project).returncode == 0


def test_no_remedy_is_said_of_what_installing_the_project_gives_nor_of_testpaths_that_would_not_be_read(tmp_path: pathlib.Path) -> None:
    """A root the installation gives is the project's own layout. `testpaths` is read only where pytest runs from its rootdir:
    of a run whose configuration lies above its folder, only the files' names are said."""
    files = {
        "pyproject.toml": '[project]\nname = "shop"\nversion = "0"\n[tool.uv.workspace]\nmembers = ["one", "two"]\n',
        "pytest.ini": "[pytest]\n",
        "one/pyproject.toml": '[project]\nname = "one"\nversion = "0"\n[build-system]\nrequires = ["hatchling"]\nbuild-backend = "hatchling.build"\n',
        "one/src/one/__init__.py": "",
        "one/tests/test_one.py": "",
        "two/pyproject.toml": '[project]\nname = "two"\nversion = "0"\n[build-system]\nrequires = ["hatchling"]\nbuild-backend = "hatchling.build"\n',
        "two/src/two/__init__.py": "",
        "two/tests/test_two.py": "",
    }
    for name, text in files.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    derived = _roots.roots(tmp_path, runs="members")
    assert [(root.path, root.remedy) for root in derived.shared] == [("one/src", None), ("two/src", None)]
    added = {root.path: root.remedy for run in derived.runs for root in run.roots}
    assert added == {
        "one/tests": "give `one/tests/test_one.py` a name pytest does not collect",
        "two/tests": "give `two/tests/test_two.py` a name pytest does not collect",
    }
    assert all("remedy" not in root.request() for root in derived.shared)
