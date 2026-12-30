"""A module that a text in `pytest_plugins` names is imported (bug 0775): by pytest, which is run here over the same project, and to
eess-py's rules. The forms are in the recorded cases (`native/conformance/cases/py-rules/plugins`)."""

from __future__ import annotations

import pathlib
import subprocess
import sys
import typing

import pytest

from eess_py import ArchRuleError, Rule, files, modules, project

FILES = {
    "a/__init__.py": "", "a/fixtures.py": "raise SystemExit('a.fixtures runs')\n",
    "b/tests/conftest.py": 'import os\n\npytest_plugins = ["a.fixtures"]\n', "b/tests/test_b.py": "def test_b() -> None: ...\n",
}


@pytest.fixture
def folder(tmp_path: pathlib.Path) -> pathlib.Path:
    for name, text in FILES.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    return tmp_path


def b_imports_nothing_of_a(folder: pathlib.Path) -> Rule:
    return modules(project(str(folder))).that().reside_in("b/**").should().not_import(files("a/**"))


def run(folder: pathlib.Path, *command: str) -> tuple[int, str]:
    ran = subprocess.run([sys.executable, "-m", *command], cwd=folder, capture_output=True, text=True)
    return ran.returncode, ran.stdout + ran.stderr


def test_what_a_conftest_names_for_pytest_is_an_import(folder: pathlib.Path) -> None:
    code, said = run(folder, "pytest", "-p", "no:cacheprovider", "b/tests")
    assert code != 0 and "a.fixtures runs" in said, said
    with pytest.raises(ArchRuleError, match=r'`pytest_plugins = \["a.fixtures"\]` imports `a.fixtures`'):
        b_imports_nothing_of_a(folder).check()
    [found] = b_imports_nothing_of_a(folder).violations()
    assert (found.file, found.line) == (str(folder / "b/tests/conftest.py"), 3)
    (folder / "arch_rules.py").write_text(
        "from eess_py import files, modules, project\n"
        "RULES = [modules(project()).that().reside_in('b/**').should().not_import(files('a/**'))]\n", encoding="utf-8")
    code, said = run(folder, "eess", "check", "--format", "terminal", "arch_rules.py")
    assert code == 1 and "b/tests/conftest.py:3" in said, said


@pytest.mark.parametrize("names", ['[name for name in ("a.fixtures",)]', "None"])
def test_a_list_that_is_computed_names_none(folder: pathlib.Path, names: typing.Any) -> None:
    (folder / "b/tests/conftest.py").write_text(f"pytest_plugins = {names}\n", encoding="utf-8")
    b_imports_nothing_of_a(folder).check()
