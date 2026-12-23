"""A name that is taken from a module of the project's own that this file's run does not find (bug 0969): `have_decorator`, `call`,
`not_call` and `not_read` say that they cannot judge it, whatever the name is, and what to do. They passed over it, so
`expect_empty()` was green. What a third party's module hands on is passed over still, installed or not (plan 0686, a limit)."""

from __future__ import annotations

import pathlib
from collections.abc import Callable

import eess_binding
import pytest

from eess_py import ArchRuleError, Project, Rule, calls, functions, project, references

TAKES = "from {module} import mark\n\n\n@mark\ndef of_b(x: int) -> None: ...\n\n\nmark(len)\n"
RULES: dict[str, Callable[[Project], Rule]] = {
    "have_decorator": lambda p: functions(p).that().have_decorator("functools.cache").should().expect_empty(),
    "call": lambda p: calls(p).that().call("functools.cache").should().expect_empty(),
    "not_call": lambda p: calls(p).should().not_call("functools.cache"),
    "not_read": lambda p: references(p).should().not_read("functools.cache"),
}
# What each says of the file: at the decorator's line and at the call's.
LINES = {"have_decorator": [4], "call": [4, 8], "not_call": [4, 8], "not_read": [4, 8]}


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


def writes(folder: pathlib.Path, texts: dict[str, str]) -> pathlib.Path:
    for name, text in texts.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")
    return folder


def member(name: str) -> str:
    return f'[project]\nname = "{name}"\nversion = "0"\n'


@pytest.fixture
def workspace(tmp_path: pathlib.Path) -> str:
    """The record's example: `marks_x` lies in the tests of one member, and a test of the other takes `mark` from it."""
    return str(writes(tmp_path, {
        "pyproject.toml": member("w") + '\n[tool.uv.workspace]\nmembers = ["apps/a", "apps/b"]\n',
        "apps/a/pyproject.toml": member("a"), "apps/b/pyproject.toml": member("b"),
        "apps/a/tests/marks_x.py": "from functools import cache as mark\n",
        "apps/a/tests/test_a.py": "import marks_x\n",
        "apps/b/tests/test_b.py": TAKES.format(module="marks_x"),
    }))


def causes(rule: Rule, file: str) -> list[tuple[int, str]]:
    """What the rule says of `file` and what to do, each a cause that nothing waives; and its `check()` is red."""
    with pytest.raises(ArchRuleError):
        rule.check()
    found = [each for each in rule.violations() if each.file.endswith(file)]
    assert found and all(each.data["bypassFilters"] for each in found), found
    return sorted((each.line, f"{each.message}; {each.suggestion}") for each in found)


@pytest.mark.parametrize("name", RULES)
def test_a_name_that_only_another_run_has_the_module_of_is_not_judged(workspace: str, name: str) -> None:
    said = causes(RULES[name](project(workspace, runs="members")), "test_b.py")
    assert sorted({line for line, _ in said}) == LINES[name], said
    for _, message in said:
        assert f"it comes from `marks_x`, and only another run of pytest finds `marks_x` (the run from `{workspace}/apps/a`)" in message


@pytest.mark.parametrize("name", RULES)
def test_where_the_run_finds_the_module_the_name_is_judged(workspace: str, name: str) -> None:
    found = RULES[name](project(workspace, runs="together")).violations()
    assert found and not any("is not known" in each.message for each in found), found


@pytest.mark.parametrize("name", RULES)
def test_a_module_in_a_folder_that_is_no_root_is_not_judged_until_that_is_given(tmp_path: pathlib.Path, name: str) -> None:
    folder = str(writes(tmp_path, {
        "app/__init__.py": "", "app/uses.py": TAKES.format(module="marks_y"),
        "tools/marks_y.py": "from functools import cache as mark\n",
    }))
    said = causes(RULES[name](project(folder)), "app/uses.py")
    assert sorted({line for line, _ in said}) == LINES[name], said
    for _, message in said:
        assert "it comes from `marks_y`, and `marks_y` is neither a module of the project nor installed in this environment, though the project's" in message
        assert 'if the program runs with `tools` on its path, add project(script_dirs=["tools"])' in message
    judged = RULES[name](project(folder, script_dirs=["tools"])).violations()
    assert judged and not any("is not known" in each.message for each in judged), judged


@pytest.mark.parametrize("module", ["app.gone", ".gone"])
@pytest.mark.parametrize("name", RULES)
def test_a_module_that_the_projects_own_package_lacks_is_not_judged(tmp_path: pathlib.Path, name: str, module: str) -> None:
    folder = str(writes(tmp_path, {"app/__init__.py": "", "app/uses.py": TAKES.format(module=module)}))
    said = causes(RULES[name](project(folder)), "app/uses.py")
    assert sorted({line for line, _ in said}) == LINES[name], said
    assert all("it comes from `app.gone`, and `app.gone` is neither a module of the project nor installed" in message for _, message in said), said


@pytest.mark.parametrize("name", RULES)
def test_what_another_projects_module_hands_on_is_passed_over(tmp_path: pathlib.Path, name: str) -> None:
    # Installed, it is passed over too, so to install it would change nothing (the plan's limit; `calls`, "imported from what is not there").
    folder = str(writes(tmp_path, {"app/__init__.py": "", "app/uses.py": TAKES.format(module="nowhere_z")}))
    rule = RULES[name](project(folder))
    rule.check()
    assert rule.violations().examined == {"have_decorator": 0, "call": 0, "not_call": 2, "not_read": 4}[name]
