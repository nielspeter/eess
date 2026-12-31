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

from eess_py import ArchRuleError, ArchWarning, calls, modules, modules_named, project, stdlib, variables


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
            modules(project("app")).should().be_free_of_cycles().rule(id="app/no-cycles"),
            calls(project("app")).should().not_call("os.environ.get", "os.environ.pop").expect_empty(),
            calls(project("app")).should().not_call("os.environ.pop").expect_empty(),
        ]
    '''), encoding="utf-8")
    said = {how: subprocess.run([sys.executable, "-m", "eess", "check", "--format", how, "arch_rules.py"], cwd=app,
                                capture_output=True, text=True) for how in ("terminal", "json", "github")}
    assert all(ran.returncode == 0 for ran in said.values()), said
    document = json.loads(said["json"].stdout)
    assert all(note.keys() == {"text", "warns"} and note["warns"] is False for note in document["notes"]), document["notes"]
    notes = [note["text"] for note in document["notes"]]
    assert notes[0] == f"read 1 Python file under `{app.resolve() / 'app'}`"
    # The environment is this one: its folder as a path from here, or whole.
    assert notes[1].startswith(f"imports resolved as Python {sys.version_info.major}.{sys.version_info.minor} does, with the packages in `")
    assert notes[1].endswith(": nothing holds 1 of the 2 modules the files import (`nobodys_package`): run the rules where their packages are installed")
    looked = ["what each rule looked at:", "  no calls in the 1 Python file read: `calls should not call 'os.environ.get', 'os.environ.pop'`, `calls should not call 'os.environ.pop'`",
              "  the only Python file read: `app/no-cycles`"]
    assert notes[2:] == [
        # Where the project's own modules are looked up, and why there (bug 1080).
        "the project's modules are imported from 1 folder (its roots): `app` (the project folder)",
        # One text in the document, and the lines of it for a person.
        " ".join([looked[0], "; ".join(line.strip() for line in looked[1:])]),
        "not checked, so that a misspelling would pass: whether `os.environ` has a `get`; whether `os.environ` has a `pop`",
    ]
    # Each rule's, the one that looked at nothing too: it declares that it may.
    assert document["rules"] == [
        {"rule": "modules should be free of cycles", "ruleId": "app/no-cycles", "examined": 1, "of": 1, "unit": "modules"},
        {"rule": "calls should not call 'os.environ.get', 'os.environ.pop'", "ruleId": None, "examined": 0, "of": 0, "unit": "calls"},
        {"rule": "calls should not call 'os.environ.pop'", "ruleId": None, "examined": 0, "of": 0, "unit": "calls"},
    ]
    # After the findings, which a reader that cuts a long text then keeps.
    assert list(document)[-2:] == ["violations", "rules"]
    # After the summary, each once, however many rules rest on it.
    lines = [f"  {line}" for line in (*notes[:3], *looked, *notes[4:])]
    [summary, *after] = said["terminal"].stderr.splitlines()[-1 - len(lines):]
    assert "3 rules across 1 file" in summary, said["terminal"].stderr
    assert after == lines
    # An annotation is for what somebody must look at: a step shows no more than ten.
    assert said["github"].stdout.splitlines() == lines


def test_a_missing_package_is_said_with_what_to_do_beside_a_start_up_line(app: pathlib.Path) -> None:
    """Coverage's `.pth` file is in nearly every environment that develops, and its line may serve any module, as far as eess-py
    knows (ADR-026 clause 3): the file is named, and what helps is said all the same."""
    (app / "arch_rules.py").write_text(
        "from eess_py import modules, project\nRULES = [modules(project(\"app\")).should().be_free_of_cycles()]\n", encoding="utf-8")
    # An environment of its own, with what this one holds: each rule that is judged in this one, by a test that runs beside this one
    # too, would name the file.
    subprocess.run([sys.executable, "-m", "venv", "--without-pip", str(app / ".own")], check=True)
    python = app / ".own/bin/python"
    asked = "import site; print(site.getsitepackages()[0])"
    installed = pathlib.Path(subprocess.run([python, "-c", asked], capture_output=True, text=True, check=True).stdout.strip())
    held = [folder for folder in sys.path if folder and not pathlib.Path(folder).is_relative_to(sys.base_prefix)]
    (installed / "held.pth").write_text("".join(f"{folder}\n" for folder in held), encoding="utf-8")
    pth = installed / "eessprobe.pth"
    pth.write_text("import sys; sys.dont_write_bytecode\nimport sys\n", encoding="utf-8")
    ran = subprocess.run([python, "-m", "eess", "check", "--format", "terminal", "arch_rules.py"], cwd=app, capture_output=True, text=True)
    assert "no folder holds 1 of the 2 modules the files import (`nobodys_package`), and whether " in ran.stderr, ran.stderr
    assert ran.stderr.count(f"`{pth.name}`") == 1, ran.stderr
    assert " serves it is not known: run the rules where their packages are installed" in ran.stderr


def test_a_rule_that_fails_says_it_after_its_report_and_a_green_warns_of_none(app: pathlib.Path) -> None:
    rule = modules(project()).that().reside_in("app/**").should().not_import(stdlib())
    # `.notes`, which holds no Python, is no part of it.
    left_out = "; left out `.made` (a hidden folder, 1 Python file)"
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    report = str(failed.value)
    assert report.index("import os") < report.index(f"  read 1 Python file under `{app.resolve()}`{left_out}"), report
    first = rule.violations().notes[0]
    assert first["text"].endswith(left_out) and first == {"text": first["text"], "warns": False}
    with pytest.warns(ArchWarning, match=r"(?s)import os.*  read 1 Python file under ") as warned:
        modules(project()).that().reside_in("app/**").should().not_import(modules_named("os")).warn()
    assert len(warned) == 1
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        calls(project()).should().not_call("os.system").expect_empty().check()


def test_a_project_with_nothing_to_read_says_what_was_left_out(app: pathlib.Path) -> None:
    (app / "app/a.py").unlink()
    [found] = modules(project()).should().not_import(stdlib()).violations()
    assert found.message.endswith(
        "not the rule. No Python file lies under the project's root `.` but in what the walk leaves out: "
        "`.made` (a hidden folder, 1 Python file)."), found.message


def test_a_green_says_what_is_python_and_was_not_read(app: pathlib.Path) -> None:
    """Bug 0931: eess-py reads `.py` files. What else is Python runs all the same, and a rule is green over what it did not read:
    `eess check` names it, `.left_out` holds each file, and a rule of its absence is no pass."""
    held = {"fast.pyx": "import socket\n", "gui.pyw": "import socket\n", "note.ipynb": "{}", "run": "#!/usr/bin/env python3\nimport socket\n",
            "start": "#!/bin/sh\nexec python3 -m app\n", "LICENSE": "", "a.pyi": ""}
    for name, text in held.items():
        (app / "app" / name).write_text(text, encoding="utf-8")
    (app / "arch_rules.py").write_text(
        "from eess_py import modules, modules_named, project\n"
        "RULES = [modules(project('app')).should().not_import(modules_named('socket'))]\n", encoding="utf-8")
    ran = subprocess.run([sys.executable, "-m", "eess", "check", "--format", "terminal", "arch_rules.py"], cwd=app, capture_output=True, text=True)
    assert ran.returncode == 0, ran.stderr
    assert ("; not read, for eess-py reads only `.py` files: 1 notebook (`app/note.ipynb`), 1 Cython source (`app/fast.pyx`), "
            "1 `.pyw` file (`app/gui.pyw`), 1 script whose first line names Python (`app/run`)\n") in ran.stderr, ran.stderr
    p = project("app")
    found = modules(p).should().not_import(modules_named("socket")).violations()
    assert list(found) == [] and [left["path"] for left in found.left_out] == ["fast.pyx", "gui.pyw", "note.ipynb", "run"], found.left_out
    with pytest.raises(ArchRuleError, match="it matches `run`, a script whose first line names Python, so nothing can be said of what is there"):
        calls(p).that().reside_in("ru*").should().not_exist().check()
    calls(p).that().reside_in("ru*.py").should().not_exist().check()


def test_a_rule_names_the_enumerations_of_a_package_that_is_not_installed(app: pathlib.Path) -> None:
    """Bug 1214: a type checker refuses a hint on a member. Where the package is not here, the rule names its class, and the run says
    that it is taken at its word. The fallback for an older Python needs no name."""
    (app / "app/a.py").write_text(textwrap.dedent("""
        import sys

        from nobodys_package.db import models

        if sys.version_info >= (3, 11):
            from enum import StrEnum
        else:
            from backports.strenum import StrEnum


        class Status(models.TextChoices):
            OPEN = "open"
            DONE = "done"


        class Level(StrEnum):
            HIGH = "high"
    """), encoding="utf-8")
    fields = variables(project()).that().are_class_fields().should()
    without = [each.element for each in fields.have_type_hints().violations()]
    assert without == ["Status.OPEN", "Status.DONE"]
    name = "nobodys_package.db.models.TextChoices"
    fields.have_type_hints(enumerations=[name]).check()
    [found] = fields.have_type_hints(enumerations=[name, "another.db.Kind"]).violations()
    assert found.message.startswith('this rule\'s target have_type_hints(enumerations=["another.db.Kind"]) names nothing: '), found.message
    assert "expect_missing" not in f"{found.message} {found.suggestion}"
    (app / "arch_rules.py").write_text(textwrap.dedent(f"""
        from eess_py import project, variables
        fields = variables(project()).that().are_class_fields()
        RULES = [fields.should().have_type_hints(enumerations=["{name}", "{name}s"]).rule(id="app/hints")]
    """), encoding="utf-8")
    check = [sys.executable, "-m", "eess", "check", "--format", "json", "arch_rules.py"]
    ran = subprocess.run(check, cwd=app, capture_output=True, text=True)
    assert ran.returncode == 0, ran
    document = json.loads(ran.stdout)
    assert document["notes"][-1]["text"] == (
        "`app/hints` takes a class for an enumeration on the rule's word, for nothing in this environment holds it, and asks its members "
        f"no hint: `{name}` (2), `{name}s` (0)")
    assert document["rules"][0]["declaredMissing"] == {name: 2, f"{name}s": 0}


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


def test_two_projects_are_each_named_and_a_workspace_is_told_how_to_install_its_packages(app: pathlib.Path) -> None:
    (app / "pyproject.toml").write_text("[tool.uv.workspace]\nmembers = []\n", encoding="utf-8")
    (app / "arch_rules.py").write_text(textwrap.dedent('''
        from eess_py import modules, project
        RULES = [modules(project(at)).should().be_free_of_cycles() for at in (".", "app")]
    '''), encoding="utf-8")
    ran = subprocess.run([sys.executable, "-m", "eess", "check", "--format", "terminal", "arch_rules.py"], cwd=app,
                         capture_output=True, text=True)
    of = [line for line in ran.stderr.splitlines() if "imports resolved as" in line]
    assert ran.returncode == 0 and len(of) == 2, ran.stderr
    whole, part = of
    assert whole.startswith(f"  `{app.resolve()}`: imports") and part.startswith(f"  `{app.resolve() / 'app'}`: imports"), of
    assert whole.endswith("are installed (`uv sync --all-packages --all-extras`)") and part.endswith("are installed"), of
