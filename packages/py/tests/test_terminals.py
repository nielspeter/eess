"""A rule's terminals (plan 0686, task 56) and a project's runs in one request (task 97), judged by the
installed `eess-binding`: `.check()` raises an `AssertionError` whose message is the kernel's report, so a
failing rule reads as a failed pytest test; `.warn()` and `.violations()` mean what eess-ts's mean (a rule
that examines nothing, an undecided subject, `expect_empty`); a refusal is typed and named; a project's rules
share one engine handle; and a workspace's runs are judged in one receipt, which carries the caller's
declaration and says beside a green what of the configuration contradicts it."""

from __future__ import annotations

import json
import os
import pathlib
import shutil
import subprocess
import sys
import textwrap
import threading
import warnings
from typing import Any

import eess_binding
import pytest

import eess_py
from eess_py import (
    ArchConfigError,
    ArchRuleError,
    DeclarationContradicted,
    Refused,
    RootsNotRead,
    calls,
    files,
    functions,
    modules,
    modules_named,
    project,
    stdlib,
)

FIXTURES = pathlib.Path(__file__).resolve().parent / "fixtures" / "roots"


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture
def app(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    """A project of three modules, one importing the standard library, run from its folder."""
    for name, text in {"app/a.py": "import os\n", "app/b.py": "X = 1\n", "app/c.py": "from app import b\n"}.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    return tmp_path


def here(path: str) -> str:
    """`path` from the folder the rules run in, absolute, as a finding names its file (bug 0788)."""
    return os.path.join(os.getcwd(), path)


def writes(rule: eess_py.Rule, terminal: str) -> str:
    """What the kernel's terminal wrote for `rule`, whole, as the engine answered it."""
    said = rule._terminal(terminal)
    return "".join(text for _, text in said["writes"])


def test_check_raises_an_assertion_error_whose_message_is_the_kernels_report(app: pathlib.Path) -> None:
    rule = modules(project()).that().reside_in("app/**").should().not_import(stdlib()).rule(id="app/no-stdlib")
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    assert isinstance(failed.value, AssertionError)
    report = writes(rule, "check")
    assert str(failed.value) == report.rstrip("\n") and "app/a.py:1" in report and "app/no-stdlib" in report
    # A finding names its file by its absolute path, as eess-ts's does; the report writes it from here (bug 0788).
    assert [(f.file, f.line, f.rule_id) for f in failed.value.violations] == [(here("app/a.py"), 1, "app/no-stdlib")]
    # A pass returns, and writes nothing.
    modules(project()).that().reside_in("app/b.py").should().not_import(stdlib()).check()


def test_a_failing_check_reads_as_a_failed_pytest_test_with_the_report(app: pathlib.Path) -> None:
    (app / "test_arch.py").write_text(textwrap.dedent('''
        from eess_py import modules, project, stdlib

        def test_no_stdlib():
            modules(project()).that().reside_in("app/**").should().not_import(stdlib()).rule(id="app/no-stdlib").check()
    '''), encoding="utf-8")
    ran = subprocess.run([sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "test_arch.py"],
                         cwd=app, capture_output=True, text=True)
    assert ran.returncode == 1, ran.stdout + ran.stderr
    assert "FAILED test_arch.py::test_no_stdlib - eess.ArchRuleError" in ran.stdout, ran.stdout
    assert "app/a.py:1" in ran.stdout and "`import os` imports `os`, which the rule forbids" in ran.stdout, ran.stdout


def test_violations_hands_back_the_findings_with_what_was_examined(app: pathlib.Path) -> None:
    found = modules(project()).that().reside_in("app/**").should().not_import(stdlib()).violations()
    assert found.examined == 3 and [f.file for f in found] == [here("app/a.py")]
    assert found.evidence["examined"] == 3 and found.left_out == [] and found.declared is None


def test_a_rule_that_examines_nothing_is_a_finding_of_every_terminal(app: pathlib.Path) -> None:
    rule = functions(project()).that().reside_in("app/**").should().have_type_hints()
    found = rule.violations()
    assert found.examined == 0 and len(found) == 1 and "so this rule checked nothing" in found[0].message, found
    with pytest.raises(ArchRuleError, match="so this rule checked nothing"):
        rule.check()
    with pytest.raises(ArchRuleError, match="so this rule checked nothing"):
        rule.warn()


def test_warn_writes_and_raises_only_for_what_no_warning_passes(app: pathlib.Path) -> None:
    rule = modules(project()).that().reside_in("app/**").should().not_import(stdlib())
    # Its report is warned, which pytest shows beside a passing test, where stderr it hides (bug 0789's F1).
    with pytest.warns(eess_py.ArchWarning, match="app/a.py:1"):
        rule.warn()
    # An undecided subject is no warning: no `.warn()` suppresses it (ADR-021), as eess-ts's.
    (app / "app" / "d.py").write_text("def f(:\n", encoding="utf-8")
    rule.project.clear()
    with pytest.raises(ArchRuleError) as failed:
        rule.warn()
    assert [f.file for f in failed.value.violations] == [here("app/d.py")] and "cannot be parsed" in str(failed.value)


def test_an_undecided_subject_fails_check_and_is_handed_back_by_violations(app: pathlib.Path) -> None:
    (app / "app" / "d.py").write_text("def f(:\n", encoding="utf-8")
    rule = modules(project()).that().reside_in("app/{b,d}.py").should().not_import(stdlib())
    with pytest.raises(ArchRuleError, match="`app/d.py` cannot be parsed"):
        rule.check()
    found = rule.violations()
    assert found.examined == 1 and found.evidence["undecided"] == 1 and [f.file for f in found] == [here("app/d.py")]


def test_expect_empty_is_the_kernels_declaration(app: pathlib.Path) -> None:
    empty = modules(project()).that().reside_in("app/*.pyi").should().expect_empty()
    empty.check()
    assert empty.violations().examined == 0
    selected = modules(project()).that().reside_in("app/b.py").should().expect_empty()
    with pytest.raises(ArchRuleError):
        selected.check()


def test_a_refusal_is_typed_and_named(app: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    # The engine judges no rule of a Python it does not read: refused by name, never passed.
    old = modules(project()).should().not_import(stdlib()).rule(id="r/old")
    environment = dict(old.project.environment(old.plan()))
    monkeypatch.setattr(old.project, "environment", lambda plan: {**environment, "version_info": [3, 11, 9]})
    with pytest.raises(Refused) as refused:
        old.check()
    assert isinstance(refused.value, ArchConfigError) and refused.value.reason == "rule-kind-not-ported"
    assert refused.value.subject == "r/old" and "Python 3.11, which eess-py does not read" in refused.value.detail
    # A project folder that is not there is refused by the engine, which reads it from the working directory (bug 0787).
    with pytest.raises(Refused) as gone:
        modules(project("nothere")).should().not_import(stdlib()).check()
    assert 'project(root="nothere") is no folder in ' in gone.value.detail
    # Where no library is used, every request is declined by name, and each terminal raises it.
    rule = modules(project()).should().not_import(stdlib())

    class Declining:
        def judge(self, request: str) -> str:
            return json.dumps({"declined": "no-binary-for-this-platform", "detail": "none here"})

    monkeypatch.setattr(rule.project, "_engine", Declining())
    for terminal in (rule.check, rule.warn, rule.violations):
        with pytest.raises(Refused, match=r"\(no-binary-for-this-platform\): none here") as declined:
            terminal()
        assert declined.value.reason == "no-binary-for-this-platform"


def test_roots_not_read_is_a_typed_refusal(tmp_path: pathlib.Path) -> None:
    shutil.copytree(FIXTURES / "configured", tmp_path / "configured")
    rule = modules(project(str(tmp_path / "configured"))).should().not_import(stdlib())
    with pytest.raises(RootsNotRead) as refused:
        rule.check()
    assert isinstance(refused.value, ArchConfigError) and isinstance(refused.value, ValueError)
    assert refused.value.reason == "roots-not-read"


def test_a_projects_rules_share_one_handle(app: pathlib.Path) -> None:
    p = project()
    one = modules(p).should().not_import(stdlib())
    two = modules(p).should().be_free_of_cycles()
    one.violations()
    two.violations()
    assert one.project.engine is two.project.engine and p._engine is not None
    assert modules(project()).should().be_free_of_cycles().project.engine is not p.engine


# ---- task 97: a workspace's runs in one request ---------------------------------------------------------------------


def configured(tmp_path: pathlib.Path) -> pathlib.Path:
    shutil.copytree(FIXTURES / "configured", tmp_path / "configured")
    return tmp_path / "configured"


def test_the_request_carries_the_shared_roots_each_run_and_the_declaration(tmp_path: pathlib.Path) -> None:
    folder = configured(tmp_path)
    p = project(str(folder), runs="members")
    request: dict[str, Any] = modules(p).should().not_import(stdlib()).request()
    derived = p.roots()
    # Each path from the project's folder, written from the working directory, as the project's root is (bug 0787).
    assert [r["path"] for r in request["roots"]] == [p.written(r.path) for r in derived.shared]
    assert [run.folder for run in derived.runs] == [".", "apps/a", "apps/b", "apps/c"]
    assert [r["folder"] for r in request["runs"]] == [p.written(run.folder) for run in derived.runs]
    assert request["runs"][1]["folder"] == f"{folder}/apps/a" and request["cwd"] == os.getcwd()
    for sent, run in zip(request["runs"], derived.runs, strict=True):
        assert [r["path"] for r in sent["roots"]] == [p.written(r.path) for r in run.roots
                                                     if r.path not in {s.path for s in derived.shared}]
    assert request["declared"] == {
        "runs": "members",
        "contradicts": "the root's `testpaths` would collect apps/a/tests, apps/b/tests together, which the caller says is not how they run",
    }
    together = modules(project(str(folder), runs="together")).should().not_import(stdlib()).request()
    assert together["declared"] == {"runs": "together"} and [r["folder"] for r in together["runs"]] == [str(folder)]


def test_each_member_is_judged_in_its_own_run_in_one_receipt_and_a_green_says_what_it_rests_on(tmp_path: pathlib.Path) -> None:
    folder = configured(tmp_path)
    # `apps/b`'s `import zz_common`: its own, run apart; `apps/a`'s or its own, run together, which is red.
    apart = modules(project(str(folder), runs="members")).that().reside_in("apps/b/**").should().not_import(files("apps/a/**"))
    with warnings.catch_warnings(record=True) as said:
        warnings.simplefilter("always")
        apart.check()
    notes = [str(w.message) for w in said if issubclass(w.category, DeclarationContradicted)]
    assert notes == [
        'judged as the caller declared its tests run (runs="members"), which the project\'s configuration contradicts: '
        "the root's `testpaths` would collect apps/a/tests, apps/b/tests together, which the caller says is not how they run"
    ]
    found = apart.violations()
    assert found.examined == 3 and list(found) == [] and found.declared is not None
    together = modules(project(str(folder), runs="together")).that().reside_in("apps/b/**").should().not_import(files("apps/a/**"))
    with pytest.raises(ArchRuleError, match="zz_common"):
        together.check()


def test_a_name_is_asked_of_the_runs_whose_files_a_rule_selects(tmp_path: pathlib.Path) -> None:
    # Bug 0915: the run of `a` has no `only_b`, and said that the name is nothing; declared missing, the run of `b` said that it is there.
    # Each member has an `app`, and `b`'s alone has a `db`: a rule over `a` that names `app.db` guards nothing there (ADR-018).
    # `c` holds no call, and a rule over the calls of every file may name what only `c` has (the second look at the fix).
    for name, text in {
        "pyproject.toml": '[project]\nname = "w"\nversion = "0"\n\n[tool.uv.workspace]\nmembers = ["a", "b", "c"]\n',
        **{f"{member}/pyproject.toml": f'[project]\nname = "{member}"\nversion = "0"\n\n[tool.pytest.ini_options]\npythonpath = ["."]\n' for member in "abc"},
        "c/only_c.py": "def go() -> None: ...\n", "c/test_c.py": "from only_c import go\n",
        "a/test_a.py": "len([])\n", "b/only_b.py": "def go() -> None: ...\n", "b/test_b.py": "import only_b\n\nonly_b.go()\n",
        "a/app/__init__.py": "", "a/app/database.py": "", "b/app/__init__.py": "", "b/app/db.py": "",
    }.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    p = project(str(tmp_path), runs="members")
    assert [run.folder for run in p.roots().runs] == [".", "a", "b", "c"]
    assert not calls(p).should().not_call("only_c.go").violations()
    with pytest.raises(ArchRuleError, match=r'expect_missing\("only_c.go"\) has expired'):
        calls(p).should().not_call("only_c.go").expect_missing("only_c.go").check()
    found = calls(p).should().not_call("only_b.go").violations()
    assert [(pathlib.Path(f.file).name, f.line) for f in found] == [("test_b.py", 3)], found
    for name, why in {"only_b.gone": "`only_b` binds no `gone`", "nowhere.go": "`nowhere` is neither a module of the project nor"}.items():
        (said,) = calls(p).should().not_call(name).violations()
        assert said.message.startswith(f'this rule\'s target not_call("{name}") names nothing: {why}'), said
    with pytest.raises(ArchRuleError, match=r'expect_missing\("only_b.go"\) has expired'):
        calls(p).should().not_call("only_b.go").expect_missing("only_b.go").check()
    in_a = calls(p).that().reside_in("a/**").should()
    (said,) = in_a.not_call("only_b.go").violations()
    assert f"names nothing: only another run of pytest finds `only_b` (the run from `{tmp_path}/b`), and this rule selects no file there" in said.message, said
    in_a.not_call("only_b.go").expect_missing("only_b.go").check()
    for folder, right in {"a": False, "b": True, "{a,b}": True}.items():
        found = modules(p).that().reside_in(f"{folder}/**").should().not_import(modules_named("app.db")).violations()
        assert [f.message for f in found] == ([] if right else ['this rule\'s target modules_named("app.db") names no module: `app` has no module `db`']), folder


# ---- after the reviews of tasks 97, 56 and 57 --------------------------------------------------------------------


def test_the_contradiction_is_said_in_every_format_and_warned_at_the_callers_line(tmp_path: pathlib.Path) -> None:
    folder = configured(tmp_path)
    (folder / "rules.py").write_text(textwrap.dedent('''
        from eess_py import files, modules, project
        RULES = [modules(project(".", runs="members")).that().reside_in("apps/b/**").should().not_import(files("apps/a/**"))]
    '''), encoding="utf-8")
    said = {f: subprocess.run([sys.executable, "-m", "eess", "check", "--format", f, "rules.py"], cwd=folder,
                              capture_output=True, text=True) for f in ("terminal", "json", "github")}
    note = "judged as the caller declared its tests run (runs=\"members\")"
    assert all(ran.returncode == 0 for ran in said.values()), said
    assert note in said["terminal"].stderr
    assert note in json.loads(said["json"].stdout)["notes"][0]["text"]
    assert said["github"].stdout.startswith("::warning title=eess::" + note), said["github"].stdout
    rule = modules(project(str(folder), runs="members")).that().reside_in("apps/b/**").should().not_import(files("apps/a/**"))
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        rule.check()
    assert [pathlib.Path(w.filename).name for w in caught] == ["test_terminals.py"], [w.filename for w in caught]


def nested(folder: pathlib.Path) -> None:
    """Python's usual layout: the project `pkg` holds its package `pkg`, and its tests beside it."""
    for name, text in {"pkg/pkg/__init__.py": "", "pkg/pkg/a.py": "import os\n", "pkg/tests/test_a.py": "import os\n"}.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")


#: Where the rules run from, the glob that selects one file under `project("pkg")`, and that file from there: from
#: above the project, `pkg` is the project; from the project's folder, it is the package (bug 0787).
NESTED = [(".", "tests/**", "pkg/tests/test_a.py"), ("pkg", "a.py", "pkg/a.py")]


@pytest.mark.parametrize(("where", "glob", "found"), NESTED)
def test_a_projects_root_is_read_from_the_folder_the_rules_run_in(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch,
                                                                   where: str, glob: str, found: str) -> None:
    nested(tmp_path)
    monkeypatch.chdir(tmp_path / where)
    rule = modules(project("pkg")).that().reside_in(glob).should().not_import(stdlib()).rule(id="pkg/no-stdlib")
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    assert f"{found}:1" in str(failed.value) and "checked nothing" not in str(failed.value), str(failed.value)
    assert [f.file for f in failed.value.violations] == [here(found)]


@pytest.mark.parametrize(("where", "root"), [("one", "."), ("one", None), (".", "one"), ("two", "../one")])
@pytest.mark.parametrize("by", ["this thread", "another thread"])
def test_a_rule_is_judged_in_the_folder_its_project_was_written_in(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch,
                                                                   where: str, root: str | None, by: str) -> None:
    # Bug 0965: the project was looked for where the process stood as the rule was judged, which any thread may change, so
    # a rule that fails in `one` passed on what each root names from `away/two`, and said that it had examined a module there.
    clean = {f"{at}/app/{name}.py": "" for at in ("away/two", "away/two/one", "away/one") for name in "ab"}
    for name, text in {"one/app/a.py": "from app import b\n", "one/app/b.py": "", "two/a.py": "", **clean}.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    monkeypatch.chdir(tmp_path / where)
    rule = modules(project() if root is None else project(root)).that().reside_in("app/a.py").should().not_import(files("app/b.py")).rule(id="app/no-b")
    if by == "another thread":
        moves = threading.Thread(target=os.chdir, args=(tmp_path / "away/two",))
        moves.start()
        moves.join()
    else:
        os.chdir(tmp_path / "away/two")
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    found = rule.violations()
    assert [f.file for f in failed.value.violations] == [f.file for f in found] == [str(tmp_path / "one/app/a.py")]
    assert found.examined == 1 and found[0].message.startswith("`from app import b` imports `app.b`"), found[0].message
    # The report leads to that file from where its reader stands: `app/a.py` would name a clean one here.
    assert "  ../../one/app/a.py:1 " in str(failed.value), str(failed.value)


def test_a_project_made_in_a_folder_that_is_gone_is_refused_by_name(app: pathlib.Path) -> None:
    rule = modules(project()).that().reside_in("app/a.py").should().not_import(stdlib())
    (app / "gone").mkdir()
    os.chdir(app / "gone")
    (app / "gone").rmdir()
    with pytest.raises(Refused, match="no longer there") as refused:
        project()
    assert (refused.value.reason, refused.value.subject) == ("no-working-directory", "project")
    # One made before is judged as it was, and its paths are shown from its own folder, for there is no other.
    with pytest.raises(ArchRuleError, match=r"(?m)^  app/a\.py:1 "):
        rule.check()


def test_a_root_above_a_project_reached_through_a_link_is_read_where_the_link_leads(tmp_path: pathlib.Path,
                                                                                   monkeypatch: pytest.MonkeyPatch) -> None:
    # The project `real/pkg` is a package with tests, so pytest puts `real/` on the path (`..` from the project's folder).
    # Reached as `work/link`, that root is `real/`, where the operating system reads `link/..`, never `work/`, where the
    # text `link/..` cancels: there a package of the same name would answer the import, and the rule would pass (the
    # enforcement review of bug 0787, its B1). The same project reached by its own name is the oracle.
    for name, text in {"real/pkg/__init__.py": "", "real/pkg/a.py": "from pkg import b\n", "real/pkg/b.py": "",
                       "real/pkg/tests/__init__.py": "", "real/pkg/tests/test_x.py": "",
                       "work/pkg/__init__.py": "", "work/pkg/b.py": ""}.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    (tmp_path / "work/link").symlink_to("../real/pkg", target_is_directory=True)
    for where, root in (("real", "pkg"), ("work", "link")):
        monkeypatch.chdir(tmp_path / where)
        rule = modules(project(root)).that().reside_in("a.py").should().not_import(files("b.py")).rule(id="pkg/no-b")
        with pytest.raises(ArchRuleError) as failed:
            rule.check()
        # The project's own `pkg/b.py`, written from the folder the rules run in.
        found = [f.message for f in failed.value.violations]
        assert found == [f"`from pkg import b` imports `pkg.b` (`{root}/b.py`), which the rule forbids: files 'b.py'"], found


def test_an_unused_exclusion_is_the_kernels_notice_and_no_finding(app: pathlib.Path) -> None:
    # As in every dialect (`filters.rs`): the same rule, the same verdict. Whether it should fail is ADR-018's question.
    rule = modules(project()).that().reside_in("app/b.py").should().not_import(stdlib()).excluding("app/gone.py")
    notice = r"\[eess\] Unused exclusion 'app/gone.py' in rule 'unnamed'"
    with pytest.warns(eess_py.ArchWarning, match=notice):
        rule.check()
    with pytest.warns(eess_py.ArchWarning, match=notice):
        assert list(rule.violations()) == []


def test_an_unused_exclusion_is_shown_beside_a_passing_pytest_test(app: pathlib.Path) -> None:
    # pytest shows a passing test's warnings, and hides its stderr: the notice that took the finding's place is seen
    # where the author looks (the enforcement review of bug 0789, its F1).
    (app / "test_arch.py").write_text(textwrap.dedent('''
        from eess_py import modules, project, stdlib

        def test_unused():
            modules(project()).that().reside_in("app/b.py").should().not_import(stdlib()).excluding("app/gone.py").check()
    '''), encoding="utf-8")
    ran = subprocess.run([sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "test_arch.py"],
                         cwd=app, capture_output=True, text=True)
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "1 passed" in ran.stdout and "Unused exclusion 'app/gone.py'" in ran.stdout, ran.stdout


def test_a_rule_reads_short_where_pytest_shows_it(app: pathlib.Path) -> None:
    rule = modules(project()).should().not_import(stdlib())
    assert repr(rule.rule(id="r")) == "ModulesRule(id='r')" and repr(rule) == "ModulesRule(3 steps)"
