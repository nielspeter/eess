"""`eess check <rules.py>…` (plan 0686, task 57), run as a person runs it, from the project's folder: a rule
file's `RULES` judged, the run ended by the kernel (its report, its summary line, its exit code); a refusal
exits 1 with its name and no stack; a file that raises, defines no `RULES` or holds something that is no rule
is a finding of the file's; the console script is installed as `eess`."""

from __future__ import annotations

import importlib.metadata
import pathlib
import subprocess
import sys
import textwrap

import eess_binding
import pytest

HEAD = "from eess_py import files, modules, project, stdlib\n\np = project()\n"


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture
def app(tmp_path: pathlib.Path) -> pathlib.Path:
    for name, text in {"app/a.py": "import os\n", "app/b.py": "X = 1\n", "lib/c.py": "import app.b\n"}.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    return tmp_path


def eess(folder: pathlib.Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-m", "eess_py", *args], cwd=folder, capture_output=True, text=True,
                          env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1"})


def rules(folder: pathlib.Path, body: str, name: str = "arch_rules.py") -> str:
    (folder / "tools").mkdir(exist_ok=True)
    (folder / "tools" / name).write_text(HEAD + textwrap.dedent(body), encoding="utf-8")
    return f"tools/{name}"


def test_a_green_run_exits_0_and_says_what_it_checked(app: pathlib.Path) -> None:
    file = rules(app, '''
        RULES = [
            modules(p).that().reside_in("lib/**").should().not_import(stdlib()).rule(id="lib/no-stdlib"),
            modules(p).that().reside_in("app/b.py").should().not_import(files("lib/**")),
        ]
    ''')
    ran = eess(app, "check", file)
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "✓ eess — 2 rules across 1 file · 0 failing" in ran.stderr, ran.stderr


def test_a_finding_exits_1_with_the_kernels_report(app: pathlib.Path) -> None:
    file = rules(app, '''
        RULES = [modules(p).that().reside_in("app/**").should().not_import(stdlib()).rule(id="app/no-stdlib")]
    ''')
    ran = eess(app, "check", "--format", "terminal", file)
    assert ran.returncode == 1, ran.stdout + ran.stderr
    out = ran.stdout + ran.stderr
    assert "app/a.py:1" in out and "app/no-stdlib" in out and "✗ eess — 1 rule across 1 file · 1 of 1 rule failing" in out, out
    json_run = eess(app, "check", "--format", "json", file)
    assert json_run.returncode == 1 and '"ruleId": "app/no-stdlib"' in json_run.stdout + json_run.stderr


def test_a_refusal_exits_1_with_its_name_and_no_stack(app: pathlib.Path) -> None:
    file = rules(app, '''
        RULES = [modules(project("nothere")).should().not_import(stdlib()).rule(id="r/gone")]
    ''')
    ran = eess(app, "check", file)
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1, out
    assert "no-working-directory" in out and "r/gone" in out and "Traceback" not in out, out


def test_a_rule_file_that_raises_is_a_finding_naming_the_error_and_its_line(app: pathlib.Path) -> None:
    file = rules(app, '''
        RULES = [modules(p).should().not_import(stdlib())]
        raise RuntimeError("the rules are not ready")
    ''')
    ran = eess(app, "check", file)
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "Traceback" not in out, out
    assert f"RuntimeError: the rules are not ready (at {file}:6)" in out, out


@pytest.mark.parametrize(("body", "says"), [
    ("X = 1\n", "defines no RULES"),
    ("RULES = [modules(p).that().reside_in('app/**')]\n", "RULES[0] is not a rule (got ModulesFilters)"),
    ("RULES = modules(p).should().not_import(stdlib())\n", "RULES is ModulesRule, not a list of rules"),
    ("RULES = []\n", "contributed no rules"),
])
def test_a_rule_file_without_rules_is_a_finding_of_the_files(app: pathlib.Path, body: str, says: str) -> None:
    ran = eess(app, "check", rules(app, body))
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1 and says in out and "Traceback" not in out, out


def test_rules_may_be_a_function_returning_them_and_the_files_folder_is_on_the_path(app: pathlib.Path) -> None:
    (app / "tools").mkdir()
    (app / "tools" / "shared.py").write_text("WHERE = 'lib/**'\n", encoding="utf-8")
    file = rules(app, '''
        from shared import WHERE

        def RULES():
            return [modules(p).that().reside_in(WHERE).should().not_import(stdlib())]
    ''')
    ran = eess(app, "check", file)
    assert ran.returncode == 0, ran.stdout + ran.stderr


@pytest.mark.parametrize("args", [[], ["lint", "x.py"], ["check"], ["check", "--format", "xml", "x.py"], ["check", "--fast", "x.py"]])
def test_a_command_line_that_is_none_exits_1(app: pathlib.Path, args: list[str]) -> None:
    ran = eess(app, *args)
    assert ran.returncode == 1 and "Traceback" not in ran.stdout + ran.stderr, ran.stdout + ran.stderr


def test_the_command_is_installed_as_eess() -> None:
    (script,) = importlib.metadata.entry_points(group="console_scripts", name="eess")
    assert script.value == "eess_py._cli:main"
    installed = pathlib.Path(sys.executable).parent / "eess"
    ran = subprocess.run([str(installed), "--help"], capture_output=True, text=True)
    assert ran.returncode == 0 and "eess check" in ran.stdout, ran.stdout + ran.stderr
