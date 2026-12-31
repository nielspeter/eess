"""`eess check <rules.py>…` (plan 0686, task 57), run as a person runs it, from the project's folder: a rule
file's `RULES` judged, the run ended by the kernel (its report, its summary line, its exit code); a refusal
exits 1 with its name and no stack; a file that raises, defines no `RULES` or holds something that is no rule
is a finding of the file's; the console script is installed as `eess`."""

from __future__ import annotations

import importlib.metadata
import json
import os
import pathlib
import subprocess
import sys
import textwrap
from collections.abc import Callable
from typing import Any

import eess_binding
import pytest

HEAD = "from eess_py import files, modules, modules_named, project, stdlib\n\np = project()\n"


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
    return subprocess.run([sys.executable, "-m", "eess", *args], cwd=folder, capture_output=True, text=True,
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


def test_each_import_that_cannot_be_judged_is_in_the_report(app: pathlib.Path) -> None:
    """Bug 0782: three packages that one module imports and nothing holds were one finding, said to be told three times, and an
    author learnt of the next as each was installed."""
    names = ["no_such_yaml", "no_such_toml", "no_such_redis"]
    (app / "app/three.py").write_text("".join(f"import {name}\n" for name in names), encoding="utf-8")
    file = rules(app, '''
        only = modules(p).that().reside_in("app/three.py").should()
        RULES = [only.not_import(stdlib()).rule(id="app/no-stdlib"), only.not_import(stdlib()).rule(id="app/no-stdlib")]
    ''')
    ran = eess(app, "check", "--format", "json", file)
    said = json.loads(ran.stdout)
    # Two rules of one id tell of each alike, so each is listed once, and said to be told twice.
    assert [(v["line"], [name for name in names if f"`{name}`" in v["message"]]) for v in said["violations"]] == [
        (line, [name]) for line, name in enumerate(names, 1)], said
    assert all("Reported 2 times in this run" in v["message"] for v in said["violations"]), said
    terminal = eess(app, "check", "--format", "terminal", file)
    assert (ran.returncode, terminal.returncode) == (1, 1)
    assert all(f"app/three.py:{line}" in terminal.stderr and f"`{name}` is neither" in terminal.stderr for line, name in enumerate(names, 1)), terminal.stderr


@pytest.mark.parametrize(("where", "glob", "found"), [(".", "tests/**", "pkg/tests/test_a.py"), ("pkg", "a.py", "pkg/a.py")])
def test_a_projects_root_is_read_from_the_folder_eess_check_is_run_in(tmp_path: pathlib.Path, where: str, glob: str,
                                                                        found: str) -> None:
    """From above the project `pkg`, it is the project; from its folder, `pkg` is its package (bug 0787)."""
    for name, text in {"pkg/pkg/__init__.py": "", "pkg/pkg/a.py": "import os\n", "pkg/tests/test_a.py": "import os\n"}.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    (tmp_path / where / "nested_rules.py").write_text(textwrap.dedent(f'''
        from eess_py import modules, project, stdlib
        RULES = [modules(project("pkg")).that().reside_in("{glob}").should().not_import(stdlib()).rule(id="pkg/no-stdlib")]
    '''), encoding="utf-8")
    ran = eess(tmp_path / where, "check", "--format", "terminal", "nested_rules.py")
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1 and f"{found}:1" in out and "1 of 1 rule failing" in out, out
    assert "checked nothing" not in out and "declined" not in out, out


def test_a_refusal_exits_1_with_its_name_and_no_stack(app: pathlib.Path) -> None:
    file = rules(app, '''
        RULES = [modules(project("nothere")).should().not_import(stdlib()).rule(id="r/gone")]
    ''')
    ran = eess(app, "check", file)
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1, out
    assert 'project(root="nothere") is no folder' in out and "r/gone" in out and "Traceback" not in out, out


def test_a_rule_file_that_raises_is_a_finding_naming_the_error_and_its_line(app: pathlib.Path) -> None:
    file = rules(app, '''
        RULES = [modules(p).should().not_import(stdlib())]
        raise RuntimeError("the rules are not ready")
    ''')
    ran = eess(app, "check", file)
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "Traceback" not in out, out
    assert f"RuntimeError: the rules are not ready (at {file}:6)" in out, out
    # The finding is at that line, for an editor to open and for GitHub to mark.
    assert f"::error file={file},line=6" in eess(app, "check", "--format", "github", file).stdout


@pytest.mark.parametrize(("body", "line"), [
    ("X = 1\nRULES = [modules(p).should(]\n", 5), ("import broken\n", 4), ("RULES = [\n    modules(p).shold(),\n]\n", 5), ("X = 1\n", 1),
], ids=["no-python", "a-module-that-is-no-python", "a-misspelt-step", "no-rules"])
def test_a_fault_of_a_rule_file_is_at_its_line(app: pathlib.Path, body: str, line: int) -> None:
    (app / "tools").mkdir(exist_ok=True)
    (app / "tools" / "broken.py").write_text("def (\n", encoding="utf-8")
    file = rules(app, body)
    ran = eess(app, "check", "--format", "json", file)
    [found] = json.loads(ran.stdout)["violations"]
    assert ran.returncode == 1 and (found["line"], pathlib.Path(found["file"]).name) == (line, pathlib.Path(file).name), found
    assert found["message"].count(f"(at {file}:") == (0 if line == 1 or "should(]" in body else 1), found


@pytest.mark.parametrize(("body", "says"), [
    ("X = 1\n", "defines no RULES"),
    ("RULES = [modules(p).that().reside_in('app/**')]\n", "RULES[0] is not a rule (got ModulesFilters)"),
    ("RULES = modules(p).should().not_import(stdlib())\n", "RULES is ModulesRule, not a list of rules"),
    ("RULES = []\n", "RULES holds no rule, so it enforces nothing"),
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
    assert script.value == "eess._cli:main" and script.dist is not None and script.dist.name == "eess"
    installed = pathlib.Path(sys.executable).parent / "eess"
    ran = subprocess.run([str(installed), "--help"], capture_output=True, text=True)
    assert ran.returncode == 0 and "eess check" in ran.stdout, ran.stdout + ran.stderr


# ---- after the reviews of tasks 97, 56 and 57 --------------------------------------------------------------------


def pytest_run(folder: pathlib.Path, test: str) -> subprocess.CompletedProcess[str]:
    (folder / "tools" / "test_rules.py").write_text(textwrap.dedent(test), encoding="utf-8")
    return subprocess.run([sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "tools/test_rules.py"],
                          cwd=folder, capture_output=True, text=True)


def test_a_misspelt_step_or_name_is_told_of_with_pythons_own_suggestion(app: pathlib.Path) -> None:
    # Python adds it as it prints an error, and not to the error's own words; 3.15 words the first otherwise.
    step = "Did you mean '.not_import' instead of '.not_imports'?" if sys.version_info >= (3, 15) else "Did you mean: 'not_import'?"
    for body, says in (
        ("RULES = [modules(p).should().not_imports(stdlib())]\n", f"has no attribute 'not_imports'. {step} (at "),
        ("RULES = [module(p).should().not_import(stdlib())]\n", "NameError: name 'module' is not defined. Did you mean: 'modules'? (at "),
        ("from eess_py import rule_of\nRULES = []\n", "cannot import name 'rule_of' from 'eess_py'"),
        ("raise AttributeError('said: with a colon')\n", "AttributeError: said: with a colon (at "),
        ("raise LookupError('no such table')\n", "LookupError: no such table (at "),
    ):
        ran = eess(app, "check", rules(app, body))
        said = ran.stdout + ran.stderr
        assert ran.returncode == 1 and says in said and "Traceback" not in said, (body, said)


def test_no_way_of_collecting_rules_passes_when_it_collected_none(app: pathlib.Path) -> None:
    # The enforcement review's B2: pytest passes a parametrize over an empty list (one skipped test, exit 0).
    rules(app, "RULES = []\n")
    bare = pytest_run(app, '''
        import pytest
        from arch_rules import RULES

        @pytest.mark.parametrize("rule", RULES)
        def test_architecture(rule):
            rule.check()
    ''')
    assert bare.returncode == 0, "pytest itself passes an empty parametrize: the reason for rules_of"
    taken = pytest_run(app, '''
        import pytest
        from arch_rules import RULES
        from eess_py import rules_of

        @pytest.mark.parametrize("rule", rules_of(RULES), ids=repr)
        def test_architecture(rule):
            rule.check()
    ''')
    assert taken.returncode != 0 and "RULES holds no rule" in taken.stdout + taken.stderr, taken.stdout
    for body in ("RULES = []\n", "def RULES():\n    return []\n", "RULES = ()\n"):
        ran = eess(app, "check", rules(app, body))
        assert ran.returncode == 1 and "RULES holds no rule" in ran.stdout + ran.stderr, (body, ran.stderr)


def test_an_exclusion_that_matches_no_finding_is_the_kernels_finding_in_eess_check(app: pathlib.Path) -> None:
    # As in every dialect (`filters.rs`, ADR-028 clause 6): the same rule, the same verdict.
    file = rules(app, '''
        RULES = [modules(p).that().reside_in("lib/**").should().not_import(stdlib()).excluding("lib/gone.py").rule(id="excl")]
    ''')
    ran = eess(app, "check", "--format", "terminal", file)
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "1 of 1 rule failing" in out, out
    assert "This exclusion excludes nothing: \"lib/gone.py\" matches no finding of 'excl'" in out and "Unused exclusion" not in out, out


def test_an_edited_rule_file_is_read_again_however_soon_and_like_it_is(app: pathlib.Path) -> None:
    """Python's bytecode cache tells a changed file by its time in whole seconds and its size: both are the same here (bug 0901)."""
    second = 1_797_966_613_000_000_000
    for part, forbidden, code in ((1, "re", 0), (2, "os", 1), (3, "re", 0)):
        file = rules(app, f'''
            RULES = [modules(p).that().reside_in("app/a.py").should().not_import(modules_named("{forbidden}"))]
        ''')
        os.utime(app / file, ns=(second + part, second + part))
        ran = eess(app, "check", file)
        assert ran.returncode == code, f"{forbidden}: {ran.stdout}{ran.stderr}"
    assert [each.name for each in (app / "tools").iterdir()] == ["arch_rules.py"]


def test_a_helper_of_another_rule_folders_name_is_never_taken_for_its_own(app: pathlib.Path) -> None:
    # The customer review's F9: `b/common.py` must not be `a/common.py`, which loaded first.
    for folder, glob in (("a", "app/**"), ("b", "lib/**")):
        (app / folder).mkdir()
        (app / folder / "common.py").write_text(f"GLOB = {glob!r}\n", encoding="utf-8")
        (app / folder / "rules.py").write_text(HEAD + textwrap.dedent(f'''
            from common import GLOB
            assert GLOB == {glob!r}, "{folder}'s rule file got another folder's common"
            RULES = [modules(p).that().reside_in(GLOB).should().not_import(files("nothing/**")).expect_missing("x")]
        '''), encoding="utf-8")
    ran = eess(app, "check", "a/rules.py", "b/rules.py")
    assert "got another folder's common" not in ran.stdout + ran.stderr, ran.stdout + ran.stderr


@pytest.mark.parametrize("raised", ["import sys\nsys.exit(0)\n", "import pytest\npytest.skip('later', allow_module_level=True)\n"])
def test_a_rule_file_that_exits_or_skips_is_a_finding_with_no_stack(app: pathlib.Path, raised: str) -> None:
    ran = eess(app, "check", rules(app, raised))
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "could not be evaluated" in out and "Traceback" not in out, out


LEAVES = """
    from eess_py import Project

    class Leaves(Project):
        def folder(self):
            raise {raised}

    RULES = [modules(Leaves(".")).should().not_import(stdlib()), modules(p).that().reside_in("lib/**").should().not_import(stdlib())]
"""


def test_what_leaves_while_a_rule_is_judged_is_a_finding_and_ctrl_c_ends_the_run(app: pathlib.Path) -> None:
    ran = eess(app, "check", rules(app, LEAVES.format(raised="SystemExit(0)")))
    said = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "SystemExit: 0 (at tools/arch_rules.py:" in said and "1 of 2 rules failing" in said, said
    assert "Traceback" not in said, said
    ran = eess(app, "check", rules(app, LEAVES.format(raised="KeyboardInterrupt")))
    assert ran.returncode not in (0, 1) and "rules failing" not in ran.stderr, ran


def test_a_step_refused_as_the_file_is_read_is_told_at_its_line(app: pathlib.Path) -> None:
    file = rules(app, '''
        from eess_py import define_condition, functions

        def whole(elements, context):
            return []

        RULES = [
            modules(p).that().reside_in("lib/**").should().not_import(stdlib()),
            functions(p).that().are_public()
            .should().satisfy(define_condition("say what they return", whole))
            .rule(id="api/returns"),
        ]
    ''')
    at, = (at for at, line in enumerate((app / file).read_text(encoding="utf-8").splitlines(), 1) if ".satisfy(" in line)
    ran = eess(app, "check", file)
    assert ran.returncode == 1 and f"  {file}:{at} — satisfy" in ran.stderr and "judges one element at a time here" in ran.stderr, ran.stderr


def test_a_finding_names_steps_as_python_does(app: pathlib.Path) -> None:
    # A misspelt name's advice is the builder's own spelling, never the plan's (`expectMissing(`).
    file = rules(app, '''
        RULES = [modules(p).that().reside_in("app/**").should().not_import(modules_named("psycopgg"))]
    ''')
    out = eess(app, "check", file).stderr
    assert "declare it with .expect_missing(\"psycopgg\")" in out and "expectMissing" not in out and "asSeverity" not in out, out


class Answering:
    """An engine handle that answers as the real one, but for the requests `instead` answers."""

    real = eess_binding.Engine

    def __init__(self, instead: Callable[[dict[str, Any]], str | None]) -> None:
        self.instead = instead
        self.inner = Answering.real()

    def judge(self, request: str) -> str:
        return self.instead(json.loads(request)) or self.inner.judge(request)

    def clear(self) -> None:
        self.inner.clear()


@pytest.mark.parametrize(("what", "instead", "says"), [
    ("a declined run", lambda r: json.dumps({"declined": "operation-not-read", "detail": "no run"}) if r.get("op") == "run" else None,
     "the run could not be ended (operation-not-read)"),
    ("a run that raised", lambda r: json.dumps({"stdout": json.dumps({"writes": [], "raise": {"name": "Error", "message": "a member threw"}}),
                                                "stderr": "", "exit": 0}) if r.get("op") == "run" else None, "eess: a member threw"),
    ("a rule the engine faulted on", lambda r: json.dumps({"fault": "panic", "detail": "planted", "at": "x.rs"})
     if r.get("op") == "rule" and "fault/one" in json.dumps(r.get("plan")) else None, "was not judged: eess's engine faulted on it"),
])
def test_what_ends_the_run_otherwise_fails_it(app: pathlib.Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str],
                                              what: str, instead: Callable[[dict[str, Any]], str | None], says: str) -> None:
    # The enforcement review's F4: each fail-closed branch of the command, pinned.
    from eess import _cli, _engine

    file = rules(app, '''
        RULES = [
            modules(p).that().reside_in("lib/**").should().not_import(stdlib()).rule(id="fault/one"),
            modules(p).that().reside_in("lib/**").should().not_import(stdlib()).rule(id="green/two"),
        ]
    ''')
    monkeypatch.chdir(app)
    monkeypatch.setattr(eess_binding, "Engine", lambda *a, **k: Answering(instead))
    monkeypatch.setattr(_engine, "_REPORTER", Answering(instead))  # the run's, and every rule's end, made as eess is imported
    code = _cli.main(["check", "--format", "terminal", file])
    out = capsys.readouterr()
    assert code == 1 and says in out.out + out.err, (what, out)


def test_the_version_names_the_build_of_eess_of_the_engine_and_of_each_dialect(app: pathlib.Path) -> None:
    # A preview wheel rebuilt is another version, `+<commits>.g<sha>` (`wheels.py --preview`), and the
    # version says which ran: eess's, the one the engine's library reports, and each dialect's (the customer re-check).
    ran = eess(app, "--version")
    engine = json.loads(eess_binding.version())["binding"]
    there = {each.metadata["Name"] for each in importlib.metadata.distributions()}
    dialects = [f"{name} {importlib.metadata.version(name)}" for name in ("eess-crossvalidate", "eess-gherkin", "eess-md", "eess-mermaid", "eess-py") if name in there]
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert ran.stdout == f"eess {importlib.metadata.version('eess')}, eess-binding {engine}, {', '.join(dialects)}\n", ran.stdout


def test_a_github_annotation_names_its_file_from_the_repository_and_not_from_the_working_folder(tmp_path: pathlib.Path) -> None:
    """Bug 1091: a project in a subfolder of its repository, the command run in the project's folder as the README says. GitHub
    shows an annotation on a file of the repository, named from the repository's folder, which a GitHub Actions run gives as
    `GITHUB_WORKSPACE`: the annotation's `file` is written from there. Outside such a run, and where the workspace does not hold
    the file, the path is from the working folder, as it was."""
    service = tmp_path / "repo" / "service"
    (service / "lending").mkdir(parents=True)
    (service / "lending" / "loans.py").write_text('import os\n\nBRANCH = os.getenv("BRANCH")\n', encoding="utf-8")
    (service / "rules.py").write_text(
        "from eess_py import project, references\n\n"
        'RULES = [references(project(".")).that().reside_in("lending/**").should().not_read("os.getenv").rule(id="lending/one-desk")]\n',
        encoding="utf-8")

    def annotation(**env: str) -> str:
        ran = subprocess.run([sys.executable, "-m", "eess", "check", "rules.py", "--format", "github"], cwd=service,
                             capture_output=True, text=True, env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1", **env})
        assert ran.returncode == 1 and ran.stdout.startswith("::error file="), ran.stdout + ran.stderr
        return ran.stdout.partition(",")[0]

    assert annotation() == "::error file=lending/loans.py"
    assert annotation(GITHUB_WORKSPACE=str(tmp_path / "repo")) == "::error file=service/lending/loans.py"
    # As a GitHub Actions run picks the format itself, and with the workspace the project's own folder.
    assert annotation(GITHUB_WORKSPACE=str(tmp_path / "repo"), GITHUB_ACTIONS="true", CI="true") == "::error file=service/lending/loans.py"
    assert annotation(GITHUB_WORKSPACE=str(service)) == "::error file=lending/loans.py"
    assert annotation(GITHUB_WORKSPACE=str(tmp_path / "elsewhere")) == "::error file=lending/loans.py"
