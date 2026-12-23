"""What a Python author reads of a rule (plan 0686, task 43): each finding framed in the text the engine read, the
steps, the waivers and the remedies named as Python writes them, a cause's fix saying first what to do and then what
does not suppress it, and why the name of an import that nothing holds does not settle it. Judged through the installed
`eess-binding`, by `rule.check()` and by `eess check`."""

from __future__ import annotations

import inspect
import json
import os
import pathlib
import re
import subprocess
import sys
import textwrap
import warnings

import eess_binding
import pytest

import eess_py
from eess_py import (
    ArchRuleError,
    ArchWarning,
    Refused,
    Rule,
    calls,
    except_handlers,
    files,
    functions,
    modules,
    modules_named,
    project,
    stdlib,
)
from eess_py._builder import CommentsRule
from eess_py._steps import SPELLING

#: What a finding that nothing suppresses says of that to a Python author.
NOTHING = "No waiver applies to this."

#: A step or a remedy only another host has.
ANOTHERS = re.compile(r"\b[a-z]+[A-Z][A-Za-z]*\b|// eess-exclude|overrides|a baseline|diff-aware|tsconfig")


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture
def app(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    """An empty project, run from its folder: each test writes its module."""
    (tmp_path / "app").mkdir()
    monkeypatch.chdir(tmp_path)
    return tmp_path


def module(app: pathlib.Path, text: str, name: str = "app/a.py") -> None:
    path = app / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(textwrap.dedent(text).lstrip("\n"), encoding="utf-8")


def in_the_app(rule_id: str | None = None) -> Rule:
    rule = modules(project()).that().reside_in("app/**").should().not_import(stdlib())
    return rule if rule_id is None else rule.rule(id=rule_id)


def report(rule: Rule) -> str:
    """The report `rule.check()` raises, what the kernel said beside it among it."""
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    return str(failed.value)


def eess(folder: pathlib.Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-m", "eess", *args], cwd=folder, capture_output=True, text=True,
                          env={"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "NO_COLOR": "1"})


# --- Code frames.

def test_a_finding_is_framed_in_the_text_of_its_file(app: pathlib.Path) -> None:
    module(app, """
        \"\"\"The app.\"\"\"
        X = 1

        import os

        Y = 2
    """)
    said = report(in_the_app())
    frame = '    1 | """The app."""\n    2 | X = 1\n    3 | \n  > 4 | import os\n    5 | \n    6 | Y = 2'
    assert frame in said, said
    [found] = in_the_app().violations()
    assert found.data["codeFrame"].startswith(frame), found.data


def test_a_cause_is_framed_as_a_finding_is_and_a_finding_of_the_rule_itself_is_not(app: pathlib.Path) -> None:
    module(app, "X = 1\nimport absentlib\n")
    found = modules(project()).that().reside_in("app/**").should().not_import(modules_named("nowhere")).violations()
    target, cause = found
    assert "codeFrame" not in target.data and target.file == "", target
    assert cause.line == 2 and "  > 2 | import absentlib" in cause.data["codeFrame"], cause


def test_a_call_over_several_lines_is_framed_at_the_line_it_begins_on(app: pathlib.Path) -> None:
    """As eess-ts frames one: a finding has one line, the call's first, and the frame shows what follows it."""
    module(app, """
        import os

        VALUE = (
            os
            .getenv(
                "A",
            )
        )
    """)
    said = report(calls(project()).that().reside_in("app/**").should().not_call("os.getenv"))
    assert "app/a.py:4 — os.getenv" in said and "  > 4 |     os\n    5 |     .getenv(\n    6 |         \"A\"," in said, said


@pytest.mark.parametrize("ends", ["\n", "\r\n", "\r"], ids=["lf", "crlf", "cr"])
def test_the_line_framed_is_the_one_python_counts(app: pathlib.Path, ends: str) -> None:
    (app / "app" / "a.py").write_bytes(ends.join(["X = 1", "", "import os", "Y = 2"]).encode())
    [found] = in_the_app().violations()
    assert found.line == 3 and "  > 3 | import os" in found.data["codeFrame"], found.data


def test_the_formats_are_the_kernels(app: pathlib.Path, capsys: pytest.CaptureFixture[str]) -> None:
    module(app, "import os\n")
    with pytest.raises(ArchRuleError) as failed:
        in_the_app("app/no-stdlib").check(format="json")
    said = json.loads(str(failed.value))
    [found] = said["violations"]
    assert (found["line"], found["ruleId"], found["kind"]) == (1, "app/no-stdlib", "violation"), found
    assert found["codeFrame"] == "  > 1 | import os", found
    with pytest.raises(ArchRuleError) as failed:
        in_the_app("app/no-stdlib").check(format="github")
    assert str(failed.value).startswith("::error file=app/a.py,line=1,title=Architecture Violation%3A app/no-stdlib::"), failed.value


# --- The words.

def test_every_name_the_host_sends_is_one_the_builder_has() -> None:
    """The spelling table, against the builder a rule is written with: each name is a function, a method or a parameter of
    it, so no remedy names a step that Python does not have."""
    held: set[str] = set()
    for name in eess_py.__all__:
        value = getattr(eess_py, name)
        held.add(name)
        members = [m for _, m in inspect.getmembers(value, inspect.isfunction)] if inspect.isclass(value) else [value]
        held.update(m.__name__ for m in members)
        for member in members:
            held.update(inspect.signature(member).parameters if callable(member) else ())
    assert set(SPELLING.values()) <= held, set(SPELLING.values()) - held
    assert all(spelt == name or "_" in spelt for name, spelt in SPELLING.items())


@pytest.mark.parametrize(("rule", "says"), [
    pytest.param(lambda: modules(project()).that().do_not_reside_in("zz/**").should().not_import(modules_named("json")),
                 'this rule\'s do_not_reside_in("zz/**") matches no file, so it leaves nothing out', id="a-dead-exclusion"),
    pytest.param(lambda: modules(project()).that().reside_in("nope/**").should().not_import(stdlib()),
                 'this rule examined zero units — reside_in("nope/**") matches no file', id="a-dead-selector"),
    pytest.param(lambda: functions(project(ignore=["none/**"])).should().have_type_hints(),
                 'this rule\'s project(ignore=…) glob "none/**" matches no file', id="a-dead-ignore"),
    pytest.param(lambda: modules(project()).should().not_import(modules_named("openai")),
                 'this rule\'s target modules_named("openai") names no module: `openai` is neither a module of the project nor installed in this environment\n'
                 '  Fix: Install the package that provides it in this environment, or correct the name. Where no environment is meant to hold it, '
                 'declare it with .expect_missing("openai"). ' + NOTHING,
                 id="a-target-that-names-nothing"),
    pytest.param(lambda: calls(project()).should().not_call("os.gettenv"),
                 'this rule\'s target not_call("os.gettenv") names nothing: `os` binds no `gettenv`', id="a-name-nothing-binds"),
    pytest.param(lambda: calls(project()).should().not_call("os.getenv").expect_missing("os.getenv"),
                 'this rule\'s .expect_missing("os.getenv") has expired', id="an-expired-declaration-of-a-name"),
    pytest.param(lambda: modules(project()).should().not_import(modules_named("json")).expect_empty(),
                 "this rule declared .expect_empty() but examined 1 unit(s)", id="an-expired-declaration-of-an-empty-selection"),
    pytest.param(lambda: comments_with_no_reason().expect_non_empty(),
                 "this rule declared .expect_non_empty() but examined zero units", id="a-selection-that-should-not-be-empty"),
    pytest.param(lambda: comments_with_no_reason(),
                 "  Fix: If that is how it should be, add .expect_empty(). If not, ", id="a-selection-that-is-empty"),
    pytest.param(lambda: modules(project()).should().not_import(files("app/**")).excluding("app.a"),
                 "declare it with .expect_all_excluded()", id="every-finding-excluded"),
])
def test_what_a_finding_names_is_written_as_the_rule_is(app: pathlib.Path, rule: object, says: str) -> None:
    module(app, "import os\nfrom app import a\n\nVALUE: str = os.getcwd()\n")
    assert callable(rule)
    said = report(rule())
    assert says in said, said
    assert not ANOTHERS.search(said), ANOTHERS.search(said)


def comments_with_no_reason() -> CommentsRule:
    return eess_py.comments(project()).that().are_type_ignores().should().have_a_reason()


def test_a_project_with_no_python_says_so_and_names_no_tsconfig(app: pathlib.Path) -> None:
    said = report(in_the_app())
    assert "this rule's source loaded zero units" in said and "a project() whose folder holds no Python file" in said, said
    assert "outranks any .expect_empty() declaration" in said and not ANOTHERS.search(said), said


def test_a_refusal_names_the_steps_as_the_rule_does(app: pathlib.Path) -> None:
    module(app, "X = 1\n")
    with pytest.raises(Refused, match=re.escape('expect_missing("yaml") declares a name no condition of the rule has in modules_named()')):
        modules(project()).should().not_import(modules_named("os")).expect_missing("yaml").check()
    with pytest.raises(Refused, match=re.escape('project(root="gone") is no folder in ')):
        modules(project("gone")).should().not_import(stdlib()).check()


def test_a_waivers_notices_are_written_after_pythons_hash(app: pathlib.Path) -> None:
    module(app, "# eess-exclude app/x: meant for a rule that has no id\nimport os\n")
    with pytest.warns(ArchWarning, match=re.escape('give the rule an id with .rule(id="<your-id>")')):
        in_the_app().violations()
    module(app, "# eess-exclude app/x\nimport os\n")
    [found] = in_the_app("app/x").violations()
    assert found.suggestion is not None and found.suggestion.endswith(NOTHING), found.suggestion


def test_a_waiver_after_another_instruction_says_that_it_is_none(app: pathlib.Path) -> None:
    """`# noqa: E501  # eess-exclude …` waived nothing and nothing said so (the reviews of #398)."""
    module(app, "import sys\nX = 1  # noqa: E501  # eess-exclude app/x: the one place\nimport os\n")
    said = report(in_the_app("app/x"))
    assert "2 of 2" in said, said
    told = "app/a.py:2 names eess-exclude for 'app/x' and waives nothing: a waiver is a comment that begins with it. Fix: write # eess-exclude app/x: <why>"
    assert told in said, said
    # Followed as it is written, on the line above the one it is to waive, it waives.
    module(app, "import sys\nX = 1  # noqa: E501\n# eess-exclude app/x: the one place\nimport os\n")
    assert [found.line for found in in_the_app("app/x").violations()] == [1]
    # A rule it does not name is not told.
    module(app, "import sys\nX = 1  # noqa: E501  # eess-exclude other/rule: the one place\nimport os\n")
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        assert len(in_the_app("app/x").violations()) == 2


def test_eess_check_says_what_was_waived_and_what_expired_in_pythons_words(app: pathlib.Path) -> None:
    module(app, "# eess-exclude app/x: the one place\nimport os\n")
    (app / "arch_rules.py").write_text(textwrap.dedent('''
        from eess_py import modules, project, stdlib
        waived = modules(project()).that().reside_in("app/**").should().not_import(stdlib()).rule(id="app/x")
        RULES = [waived]
    '''), encoding="utf-8")
    ran = eess(app, "check", "--format", "terminal", "arch_rules.py")
    assert ran.returncode == 0 and "1 finding suppressed by inline # eess-exclude comments." in ran.stderr, ran.stderr
    with (app / "arch_rules.py").open("a", encoding="utf-8") as rules:
        rules.write('RULES = [modules(project()).that().reside_in("app/**").should().not_import("x") if False else waived.expect_empty()]\n')
    ran = eess(app, "check", "--format", "terminal", "arch_rules.py")
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "this rule declared .expect_empty() but examined 1 unit(s)" in out, out
    assert out.count("the declaration has expired") == 1 and not ANOTHERS.search(out), out


def test_a_rules_sentence_names_its_subject_in_words(app: pathlib.Path) -> None:
    module(app, "try:\n    X = 1\nexcept Exception:\n    pass\n")
    said = report(except_handlers(project()).that().reside_in("app/**").and_().catch_broadly().should().not_be_silent())
    assert "  Rule: except handlers that reside in 'app/**' and catch broadly should not be silent\n" in said, said
    assert not ANOTHERS.search(said), ANOTHERS.search(said)


def test_a_silent_handler_is_offered_the_waiver_that_waives_it_and_none_where_none_can(app: pathlib.Path) -> None:
    module(app, "try:\n    X = 1\nexcept ValueError:\n    pass\n")
    rule = except_handlers(project()).that().reside_in("app/**").should().not_be_silent()
    [found] = rule.violations()
    assert found.suggestion == "Log the exception or raise it again, or catch only the exceptions the code has an answer to.", found
    [found] = rule.rule(id="app/quiet").violations()
    waiver = "# eess-exclude app/quiet: <why>"
    assert found.suggestion is not None and f"or waive it and say why: `{waiver}` on the line above the `except`." in found.suggestion, found
    # Followed as it reads, it waives.
    module(app, f"try:\n    X = 1\n{waiver.replace('<why>', 'a number is not needed here')}\nexcept ValueError:\n    pass\n")
    assert rule.rule(id="app/quiet").violations() == []


def test_a_name_written_where_a_target_goes_is_told_the_target(app: pathlib.Path) -> None:
    module(app, "import sqlite3\n")
    with pytest.raises(Refused, match=re.escape('not_import() takes modules_named("sqlite3"), not "sqlite3"')):
        modules(project()).should().not_import("sqlite3").check()  # type: ignore[arg-type]
    [found] = modules(project()).should().not_import(modules_named("sqlite3")).violations()
    assert found.line == 1, found


# --- A refusal under pytest: the author's line and what to write, and none of eess's source.

REFUSED = """
    from eess_py import modules, project, stdlib

    def test_rule() -> None:
        {}
"""


@pytest.mark.parametrize(("line", "says", "files"), [
    pytest.param('modules(project()).should().not_import("sqlite3").check()', 'not_import() takes modules_named("sqlite3"), not "sqlite3"', {}, id="refused"),
    pytest.param('modules(project()).should().not_import("sqlite3").violations()', 'not_import() takes modules_named("sqlite3"), not "sqlite3"', {},
                 id="refused, asked for its findings"),
    pytest.param('modules(project(script_dirs=["gone"])).should().not_import(stdlib()).check()', "`script_dirs` names 'gone'", {}, id="roots not read"),
    pytest.param("modules(project()).should().not_import(stdlib()).check()", "pyproject.toml does not read", {"pyproject.toml": "[project\n"},
                 id="a configuration that does not read"),
])
def test_a_rule_written_wrong_shows_its_author_no_line_of_eess(app: pathlib.Path, line: str, says: str, files: dict[str, str]) -> None:
    module(app, "X = 1\n")
    module(app, REFUSED.format(line), "rules/test_rule.py")
    for name, text in files.items():
        module(app, text, name)
    # Its configuration is not pytest's to read here: `-c` names one of its own.
    module(app, "[pytest]\n", "rules/pytest.ini")
    ran = subprocess.run([sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "-c", "rules/pytest.ini", "--rootdir", ".", "rules/test_rule.py"],
                         cwd=app, capture_output=True, text=True)
    assert ran.returncode == 1 and says in ran.stdout and f">       {line}" in ran.stdout, ran.stdout + ran.stderr
    assert "eess_py/" not in ran.stdout and "/eess/" not in ran.stdout and "def " not in ran.stdout.replace("def test_rule() -> None:", ""), ran.stdout


@pytest.mark.parametrize(("broken", "says", "shown"), [
    ("sys, 'executable', 'gone/python'", "gone/python does not run", False),
    ("eess_binding, 'answered', lambda said: said['nothing']", "TypeError", True),
], ids=["an interpreter that does not run", "a fault of eess's own"])
def test_only_what_is_eesss_own_fault_shows_where_in_eess_it_was(app: pathlib.Path, broken: str, says: str, shown: bool) -> None:
    module(app, "X = 1\n")
    module(app, f"""
        import sys
        import eess_binding
        from eess_py import modules, project, stdlib

        def test_rule(monkeypatch) -> None:
            monkeypatch.setattr({broken})
            modules(project()).should().not_import(stdlib()).check()
    """, "rules/test_rule.py")
    ran = subprocess.run([sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "rules/test_rule.py"], cwd=app, capture_output=True, text=True)
    assert ran.returncode == 1 and says in ran.stdout, ran.stdout + ran.stderr
    assert ("/eess/_runtime.py" in ran.stdout) is shown, ran.stdout


# --- What is not the engine's to spell (bug 0877).

def test_what_the_author_wrote_and_the_code_says_come_back_letter_for_letter(app: pathlib.Path) -> None:
    # Each text holds steps' names as TypeScript writes them, called and not: the author's own words, and the project's code.
    rule_id, because = "app/our-notImport(x)", "our JavaScript helper resideIn(x) reads them, as resideInFile does"
    suggestion, comment = "call exceptHandlers(x) of our own, never notImport", "# type: ignore[resideIn(a), notImport]"
    module(app, f"x = 1  {comment}\n")
    ours = eess_py.comments(project()).that().reside_in("app/**").and_().are_type_ignores().should().have_a_reason() \
        .rule(id=rule_id, because=because, suggestion=suggestion)
    [found] = ours.violations()
    assert (found.rule_id, found.because, found.suggestion) == (rule_id, because, suggestion)
    assert comment in found.message, found
    (app / "arch_rules.py").write_text(textwrap.dedent(f'''
        from eess_py import comments, project
        RULES = [comments(project()).that().reside_in("app/**").and_().are_type_ignores().should().have_a_reason()
                 .rule(id={rule_id!r}, because={because!r}, suggestion={suggestion!r})]
    '''), encoding="utf-8")
    said = {how: eess(app, "check", "--format", how, "arch_rules.py") for how in ("terminal", "json")}
    assert all(ran.returncode == 1 for ran in said.values()), said
    for text in (report(ours), said["terminal"].stdout + said["terminal"].stderr):
        missing = [words for words in (rule_id, because, suggestion, f"`{comment}`", f"> 1 | x = 1  {comment}") if words not in text]
        assert not missing, (missing, text)
        # The rule's own sentence is the engine's, in Python's spelling.
        assert "reside_in(x)" not in text and "not_import(x)" not in text and "except_handlers(x)" not in text, text
    [written] = json.loads(said["json"].stdout)["violations"]
    assert (written["ruleId"], written["because"], written["suggestion"]) == (rule_id, because, suggestion)
    assert comment in written["message"], written


# --- A cause's fix, and the name of an import that nothing holds.

def test_a_causes_fix_begins_with_what_to_do(app: pathlib.Path) -> None:
    module(app, "import importlib\n\n\ndef load(name):\n    return importlib.import_module(name)\n")
    [_, cause] = in_the_app().violations()
    assert cause.message == "what `importlib.import_module` imports is not known: it imports a module by name when it runs", cause
    assert cause.suggestion is not None, cause
    assert cause.suggestion.startswith("Write an import statement, or leave this module out of the rule"), cause.suggestion
    assert cause.suggestion.endswith(f". {NOTHING}"), cause.suggestion


def test_a_cycles_cause_names_the_option_as_python_writes_it(app: pathlib.Path) -> None:
    module(app, "import app.b\n")
    module(app, "import importlib\nimportlib.import_module(f'{__name__}.c')\n", "app/b.py")
    [cause] = [found for found in modules(project()).that().reside_in("app/**").should().be_free_of_cycles().violations()
                   if "is not known" in found.message]
    assert cause.suggestion is not None and 'ask with `be_free_of_cycles(ignoring="deferred-imports")`' in cause.suggestion, cause


def test_a_handler_that_may_catch_broadly_is_told_each_way_out(app: pathlib.Path) -> None:
    module(app, "def f(kinds):\n    try:\n        f(1)\n    except kinds:\n        pass\n")
    rule = except_handlers(project()).that().catch_broadly().should().not_be_silent()
    [cause] = rule.violations()
    assert cause.message == "whether `except kinds` catches broadly is not known: what `kinds` holds is not read", cause
    assert cause.suggestion is not None and cause.suggestion.startswith(
        "Name the exceptions in the handler itself, or log the exception or raise it again, for then what it catches does not matter. "), cause


@pytest.mark.parametrize(("bearer", "named"), [
    (".gen/absentlib.py", ".gen/absentlib.py"),
    ("__pypackages__/3.12/lib/absentlib/__init__.py", "__pypackages__/3.12/lib/absentlib"),
    (".eggs/absentlib-1.0.egg/absentlib/__init__.py", ".eggs/absentlib-1.0.egg/absentlib"),
])
def test_an_import_that_nothing_holds_names_what_bears_its_name(app: pathlib.Path, bearer: str, named: str) -> None:
    """The trial's defect 1 (R1 of the enforcement review): a name nothing holds settles nothing where a file of the
    project bears it, and the message did not say which file that is."""
    module(app, "import absentlib\n")
    rule = modules(project()).that().reside_in("app/**").should().not_import(modules_named("json"))
    assert rule.violations() == [], "nothing bears the name, so it is not `json`"
    module(app, "X = 1\n", bearer)
    [cause] = rule.violations()
    assert cause.message == ("what `import absentlib` imports is not known: `absentlib` is neither a module of the project nor "
                             f"installed in this environment, though the project's `{named}` bears the name"), cause.message
    over = named.rpartition("/")[0]
    assert cause.suggestion is not None and cause.suggestion.startswith(
        f"Install the package that provides it in this environment, correct the name, or, if the program runs with `{over}` on its path, "
        f'add project(script_dirs=["{over}"]). '), cause
    # Followed as it reads, for the last of the three: the folder given is walked, and what the import names is known.
    given = modules(project(script_dirs=[over])).that().reside_in("app/**").should().not_import(modules_named("json"))
    assert given.violations() == [], given.violations()


@pytest.mark.parametrize("name, what, called", [
    ("subprocess", "the module `subprocess`", "subprocess.run"),
    ("yaml_of_nobody", "a module that the project imports", "yaml_of_nobody.load"),
])
def test_a_module_named_as_a_call_is_no_missing_name(app: pathlib.Path, name: str, what: str, called: str) -> None:
    """Bug 0914: a module never comes to be called, so a declaration that it is missing would never expire, over every call of
    what it defines. It is not offered, and one that is written is told."""
    module(app, f"import {name}\n\n{called}('x')\n")
    asked = calls(project()).should()
    dead, = asked.not_call(name).violations()
    assert dead.suggestion is not None and dead.suggestion.startswith(f"Name what the module defines (`{name}.…`)."), dead
    declared, = asked.not_call(name).expect_missing(name).violations()
    assert declared.message == f'this rule\'s .expect_missing("{name}") has expired: `{name}` is {what}.', declared
    # What it says to do finds what the rule was written for.
    assert [each.line for each in asked.not_call(called).violations() if "forbids" in each.message] == [3]


@pytest.mark.parametrize(("written", "files"), [
    ("import pytest.page", {}),
    ("import lib.page", {"lib/__init__.py": "", "lib/other.py": ""}),
    ("from lib.other import gone", {"lib/__init__.py": "from .page import X\n", "lib/other.py": ""}),
], ids=["an installed package's", "another folder's", "a relative import"])
def test_no_folder_is_offered_that_would_not_give_the_name(app: pathlib.Path, written: str, files: dict[str, str]) -> None:
    """A package that has an `__init__.py` is found before a folder of its name that has none, wherever that is: its folder given
    changes nothing, so it is no advice (random rules, seed 243515407)."""
    module(app, f"{written}\n")
    for name, text in {**files, **{f"old/{package}/page.py": "import app.a\nX = 1\n" for package in ("pytest", "lib")}}.items():
        module(app, text, name)
    causes = modules(project()).that().do_not_reside_in("old/**").should().be_free_of_cycles().violations()
    said = [cause for cause in causes if ".page`" in cause.message]
    assert said and all(cause.suggestion is not None and cause.suggestion.startswith(
        "Install the package that provides it in this environment, or correct the name. ") for cause in said), causes
    given = modules(project(script_dirs=["old"])).that().do_not_reside_in("old/**").should().be_free_of_cycles().violations()
    assert [cause.message for cause in given if ".page`" in cause.message] == [cause.message for cause in said], given


def test_a_file_with_no_facts_says_what_to_do_with_it(app: pathlib.Path) -> None:
    module(app, "import os\ndef f(:\n")
    [cause] = in_the_app().violations()
    version = f"{sys.version_info[0]}.{sys.version_info[1]}"
    assert cause.message.startswith(f"`app/a.py` cannot be parsed: a syntax error for Python {version}, which runs these rules ("), cause
    assert cause.suggestion is not None and cause.suggestion.startswith('Correct it, or leave it out: project(ignore=["app/a.py"]). '), cause
    assert "  > 2 | def f(:" in cause.data["codeFrame"], cause.data
