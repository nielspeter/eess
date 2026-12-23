"""What a green rests on, as a Python author reads it (plan 0686, task 42): which folder was read and what the walk left out,
which environment the rules were judged in and what it holds nothing for, and what a rule did not check. Said once beside
the summary of `eess check`, after the report of a rule that fails, and handed back by `.violations()`."""

from __future__ import annotations

import json
import pathlib
import subprocess
import sys
import textwrap
import warnings

import eess_binding
import pytest

from eess_py import ArchRuleError, calls, modules, project, stdlib


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture
def app(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    """A project with a module, one hidden folder of Python and one of none, run from its folder."""
    for name, text in {"app/a.py": "import os\nimport nobodys_package\n", ".made/b.py": "", ".notes/c.md": ""}.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    return tmp_path


def test_a_green_run_says_once_what_it_rests_on(app: pathlib.Path) -> None:
    (app / "arch_rules.py").write_text(textwrap.dedent('''
        from eess_py import calls, modules, project
        RULES = [
            modules(project("app")).should().be_free_of_cycles(),
            calls(project("app")).should().not_call("os.environ.get").expect_empty(),
        ]
    '''), encoding="utf-8")
    said = {how: subprocess.run([sys.executable, "-m", "eess_py", "check", "--format", how, "arch_rules.py"], cwd=app,
                                capture_output=True, text=True) for how in ("terminal", "json", "github")}
    assert all(ran.returncode == 0 for ran in said.values()), said
    notes = json.loads(said["json"].stdout)["notes"]
    assert notes[0] == f"read 1 Python file under `{app.resolve() / 'app'}`"
    # The environment is this one: its folder as a path from here, or whole.
    assert notes[1].startswith(f"imports resolved as Python {sys.version_info.major}.{sys.version_info.minor} does, with the packages in `")
    assert ": nothing holds 1 of the 2 names the files import (`nobodys_package`), and a rule needs an environment" in notes[1]
    assert notes[2:] == ["not checked of the names a rule asks for: what `os.environ.get` names past `os.environ`"]
    # After the summary, each once, however many rules rest on it.
    [summary, *after] = said["terminal"].stderr.splitlines()[-4:]
    assert "2 rules across 1 file" in summary, said["terminal"].stderr
    assert after == [f"  {note}" for note in notes]
    assert said["github"].stdout.splitlines() == [f"::notice title=eess::{note}" for note in notes]


def test_a_rule_that_fails_says_it_after_its_report_and_a_green_warns_of_none(app: pathlib.Path) -> None:
    rule = modules(project()).that().reside_in("app/**").should().not_import(stdlib())
    # `.notes`, which holds no Python, is no part of it.
    left_out = "; left out `.made` (a hidden folder, 1 Python file)"
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    report = str(failed.value)
    assert report.index("import os") < report.index(f"  read 1 Python file under `{app.resolve()}`{left_out}"), report
    assert rule.violations().notes[0].endswith(left_out)
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        calls(project()).should().not_call("os.system").expect_empty().check()


def test_a_project_with_nothing_to_read_says_what_was_left_out(app: pathlib.Path) -> None:
    (app / "app/a.py").unlink()
    [found] = modules(project()).should().not_import(stdlib()).violations()
    assert found.message.endswith(
        "not the rule. No Python file lies under the project's root `.` but in what the walk leaves out: "
        "`.made` (a hidden folder, 1 Python file)."), found.message


def test_run_from_another_folder_than_the_projects_it_names_the_folder_it_read(
        app: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    (app / "tools").mkdir()
    (app / "tools/run.py").write_text("", encoding="utf-8")
    monkeypatch.chdir(app / "tools")
    rule = modules(project()).that().reside_in("app/**").should().not_import(stdlib())
    [found] = rule.violations()
    assert "app/**" in found.message, found
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    assert f"  read 1 Python file under `{app.resolve() / 'tools'}`" in str(failed.value).splitlines()
