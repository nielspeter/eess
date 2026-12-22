"""A rule that is written and never judged (bug 0873): each way of forgetting its terminal fails, on the author's line, in
whatever runs it, and says what to write; a rule that its text hands to anything is left alone, judged or not. What each
way does is asked of pytest, unittest and `eess check` themselves, over a project whose rule has a violation."""

from __future__ import annotations

import pathlib
import re
import subprocess
import sys

import pytest

from eess_py import modules, project, stdlib

HEAD = "import pytest\nfrom eess_py import Terminals, calls, files, modules, project, rules_of, stdlib\n\np = project('.')\n"
#: Each way of forgetting the terminal, as the body of a test, or as a test of its own (`def test`). The line the error is to
#: name is marked, and so is the place its remedy is written at (`@@`).
FORGOTTEN = {
    "no terminal": "modules(p).should().not_import(stdlib())@@  # <-",
    "no terminal, over lines": "(\n    modules(p)\n    .that().reside_in('app/**')\n    .should()\n    .not_import(  # <-\n        stdlib(),\n    )@@\n)",
    "a last step that is no condition": "modules(p).should().not_import(stdlib()).rule(id='a/b').because('så er æ en vej')@@  # <-",
    "steps of one name": "modules(p).should().not_import(stdlib()).excluding('a').excluding('b')@@  # <-",
    "names given with a star": "names = ['os.getenv']\n(\n    calls(p)  # <-\n    .should()\n    .not_call(*names)@@\n)",
    "a name never read": "rule = modules(p).should().not_import(stdlib())@@  # <-",
    "a typed name never read": "rule: Terminals = modules(p).should().not_import(stdlib())@@  # <-",
    "a name, and no terminal": "rule = modules(p).should().not_import(stdlib())@@  # <-\nrule",
    "in a block": "if p is not None:\n    for _ in range(2):\n        modules(p).should().not_import(stdlib())@@  # <-",
    "beside one that is judged": "modules(p).should().not_import(files('app/a.py')).check()\nmodules(p).should().not_import(stdlib())@@  # <-",
    "in a function the test calls": "def layers():\n    modules(p).should().not_import(stdlib())@@  # <-\nlayers()",
    "no condition": "modules(p).that().reside_in('app/**')@@  # <-",
    "no condition after should": "modules(p).that().reside_in('app/**').should()@@  # <-",
    # A terminal that is not called: the rule's own line is told, and the error names the terminal's.
    "check, not called": "modules(p).should().not_import(stdlib()).check@@  # <-",
    "check, not called, over lines": "(\n    modules(p)\n    .should().not_import(stdlib())  # <-\n    .check@@\n)",
    "check, asserted and not called": "assert modules(p).should().not_import(stdlib()).check@@  # <-",
    "check, named and never called": "check = modules(p).should().not_import(stdlib()).check@@  # <-",
    "a name, and check not called": "rule = modules(p).should().not_import(stdlib())  # <-\nrule.check@@",
    "a name, and check asserted": "rule = modules(p).should().not_import(stdlib())  # <-\nassert rule.check@@",
    "a name alone, and then check not called": "rule = modules(p).should().not_import(stdlib())  # <-\nrule\nrule.check@@",
    "warn, not called": "rule = modules(p).should().not_import(stdlib())  # <-\nrule.warn@@",
    "violations, not called": "rule = modules(p).should().not_import(stdlib())  # <-\nrule.violations@@",
}
#: What each error says, and what an author who does it to the letter writes there.
REMEDIES = {
    "this rule is never judged, so it can never fail: end it with `.check()`": ".check()",
    "is not called, so this rule is never judged and can never fail: write its parentheses there": "()",
    "this chain is no rule yet, and nothing judges it: give it a condition after `should()`, and end it with `.check()`":
        ".should().not_import(stdlib()).check()",
}


@pytest.fixture
def folder(tmp_path: pathlib.Path) -> pathlib.Path:
    (tmp_path / "app").mkdir()
    (tmp_path / "app/a.py").write_text("X = 1\n", encoding="utf-8")
    (tmp_path / "app/b.py").write_text("import os\nos.getenv('X')\n", encoding="utf-8")
    return tmp_path


def ran(folder: pathlib.Path, *args: str) -> str:
    done = subprocess.run([sys.executable, *args], cwd=folder, capture_output=True, text=True, env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1", "COLUMNS": "200"})
    return f"{done.stdout}{done.stderr}\nexit {done.returncode}"


def written(remedies: dict[str, str]) -> tuple[str, list[int]]:
    """A test file of one test for each form, the remedy given for it written in it, and the line each marks."""
    text = HEAD
    for n, (form, body) in enumerate(FORGOTTEN.items()):
        body = body.replace("@@", remedies.get(form, ""))
        if "def test(" not in body:
            body = "def test():\n" + "".join(f"    {line}\n" for line in body.splitlines())
        text += "\n\n" + body.replace("def test(", f"def test_{n}(").rstrip() + "\n"
    return text, [n for n, line in enumerate(text.splitlines(), 1) if "# <-" in line]


def test_each_way_of_forgetting_it_fails_on_the_authors_line_and_its_remedy_judges_the_rule(folder: pathlib.Path) -> None:
    pytest_ = ("-m", "pytest", "-q", "-p", "no:cacheprovider", "test_arch.py")
    text, lines = written({})
    (folder / "test_arch.py").write_text(text, encoding="utf-8")
    said = ran(folder, *pytest_, "--tb=line")
    # `--tb=line` names the last line pytest shows of each failure: the author's, and none of eess-py's.
    failed = re.findall(r"test_arch\.py:(\d+): TypeError: (.*)$", said, re.M)
    assert [int(line) for line, _ in failed] == lines and len(lines) == len(FORGOTTEN), said
    assert f"{len(FORGOTTEN)} failed" in said and "passed" not in said, said
    # The remedy its error names, written there: the rule is judged, and fails (ADR-009 rule 2). No error names a way not to.
    remedies = {form: next(fix for words, fix in REMEDIES.items() if words in message)
                for form, (_, message) in zip(FORGOTTEN, failed, strict=True)}
    assert set(remedies.values()) == set(REMEDIES.values()) and not any("`_`" in message for _, message in failed), failed
    told = [(text.splitlines()[int(line) - 1], name) for _, what in failed for name, line in re.findall(r"^`(\.\w+)` on line (\d+)", what)]
    assert len(told) == list(remedies.values()).count("()") and all(name in line for line, name in told), failed
    remedies["no condition after should"] = ".not_import(stdlib()).check()"
    (folder / "test_arch.py").write_text(written(remedies)[0], encoding="utf-8")
    said = ran(folder, "-W", "error::UserWarning", *pytest_, "--tb=no")
    raised = {int(n): what for n, what in re.findall(r"^FAILED test_arch\.py::test_(\d+)(?:\[.*\])? - (?:\w+\.)*(\w+)", said, re.M)}
    # `warn()` warns what it finds, here an error; what `violations()` returns and nothing reads is bug 0890's.
    others = {"warn, not called": "ArchWarning", "violations, not called": None}
    assert {form: raised.get(n) for n, form in enumerate(FORGOTTEN)} == {form: others.get(form, "ArchRuleError") for form in FORGOTTEN}, said


#: `rule.check` of a rule made elsewhere, as a test of its own. `rules_test(RULES)` has no `.check` to leave uncalled (bug 0891).
ELSEWHERE = {
    "RULES, parametrized by hand": "@pytest.mark.parametrize('rule', rules_of([RULE]), ids=repr)\ndef test(rule):\n    rule.check\n",
    "a fixture's": "@pytest.fixture\ndef rule():\n    return RULE\n\n\ndef test(rule):\n    rule.check\n",
    "each of a loop": "def test():\n    for rule in rules_of([RULE]):\n        rule.check\n",
    "a helper's": "def layer():\n    return RULE\n\n\ndef test():\n    layer().check\n",
}


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="bug 0872: `rule.check`, not called, passes where the rule was made elsewhere")
@pytest.mark.parametrize("form", ELSEWHERE)
def test_a_terminal_not_called_of_a_rule_made_elsewhere(folder: pathlib.Path, form: str) -> None:
    (folder / "test_arch.py").write_text(f"{HEAD}\n\n" + ELSEWHERE[form].replace("RULE", "modules(p).should().not_import(stdlib())"), encoding="utf-8")
    said = ran(folder, "-m", "pytest", "-q", "-p", "no:cacheprovider", "test_arch.py")
    if "1 passed" not in said and "1 failed" not in said:
        raise RuntimeError(said)  # the test did not run: that is no miss
    assert "1 failed" in said


def test_the_other_remedy_its_error_names_and_the_name_that_says_it_is_not_judged(folder: pathlib.Path) -> None:
    rule = "modules(p).should().not_import(stdlib())"
    (folder / "arch_rules.py").write_text(f"{HEAD}RULES = [{rule}]\n", encoding="utf-8")
    said = ran(folder, "-m", "eess_py", "check", "arch_rules.py")
    assert "app/b.py:1" in said and said.endswith("exit 1"), said
    (folder / "test_arch.py").write_text(f"{HEAD}\n\ndef test():\n    _rule = {rule}\n", encoding="utf-8")
    assert "1 passed" in ran(folder, "-m", "pytest", "-q", "-p", "no:cacheprovider", "test_arch.py")


def test_unittest_a_script_and_a_rule_file_say_so_too(folder: pathlib.Path) -> None:
    rule = "modules(project('.')).should().not_import(stdlib())"
    head = "from eess_py import modules, project, stdlib\n"
    (folder / "test_unit.py").write_text(
        f"import unittest\n{head}\n\nclass Arch(unittest.IsolatedAsyncioTestCase):\n    def test_a(self):\n        {rule}\n\n"
        f"    async def test_b(self):\n        rule = {rule}\n", encoding="utf-8")
    said = ran(folder, "-m", "unittest", "test_unit")
    assert 'test_unit.py", line 7, in test_a' in said and 'test_unit.py", line 10, in test_b' in said and "FAILED (errors=2)" in said, said
    (folder / "script.py").write_text(f"{head}{rule}\n", encoding="utf-8")
    said = ran(folder, "script.py")
    assert 'script.py", line 2, in <module>' in said and "this rule is never judged" in said and said.endswith("exit 1"), said
    # A rule beside `RULES`, not in it: `eess check` judged the others, and was green.
    (folder / "arch_rules.py").write_text(
        f"{head}from eess_py import files\n{rule}\nRULES = [modules(project('.')).should().not_import(files('app/a.py'))]\n", encoding="utf-8")
    said = ran(folder, "-m", "eess_py", "check", "arch_rules.py")
    assert "this rule is never judged" in said and "(at arch_rules.py:3)" in said and said.endswith("exit 1"), said


#: A test file whose rules are each handed to something, some of them never judged: none is told of.
HELD = HEAD + '''
import builtins
import inspect
import pdb
import unittest
from dataclasses import dataclass

import common

some = modules(p).that().reside_in("app/**")
base = some.should().not_import(stdlib())
RULES = [some.should().not_import(files("app/a.py")), some.should().be_free_of_cycles()]


@dataclass
class Layers:
    domain: Terminals
    other: Terminals


def layers():
    kept = some.should().not_import(files("app/a.py"))
    other = modules(p).should().not_import(stdlib())
    return Layers(kept, other)


class Shared:
    rule = some.should().not_import(files("app/a.py"))


def shared():
    global of_all
    of_all = some.should().not_import(files("app/a.py"))


def every():
    first = some.should().not_import(files("app/a.py"))
    second = base
    return locals()


@pytest.fixture
def rule():
    return some.should().not_import(files("app/a.py"))


@pytest.fixture(autouse=True)
def yielded():
    yield some.should().not_import(files("app/a.py"))


def test_a_base_chain_used_twice():
    some.should().not_import(files("app/a.py")).check()
    some.should().be_free_of_cycles().check()
    assert base.excluding("app.b").violations().examined == base.violations().examined == 2


@pytest.mark.parametrize("each", rules_of(RULES), ids=repr)
def test_a_parametrized_rule(each):
    each.check()


@pytest.mark.parametrize("each", [some.should().not_import(files("app/a.py")), some.should().be_free_of_cycles()])
def test_a_parametrized_rule_of_its_own(each):
    each.check()


def test_a_rule_of_a_fixture(rule):
    rule.check()


def test_a_fixtures_rule_not_asked_for(rule):
    pass


def test_one_of_a_helpers_rules():
    layers().domain.check()
    every()["first"].check()


def test_a_rule_of_the_module_and_of_a_class():
    shared()
    of_all.check()
    Shared.rule.check()


def test_beside_one_on_its_line_that_is_forgotten():
    # The first is judged, and fails before the second is written.
    with pytest.raises(AssertionError):
        some.should().not_import(stdlib()).check(); some.should().not_import(stdlib())


def test_one_of_a_tests_own_rules():
    named = {"a": some.should().not_import(files("app/a.py")), "b": some.should().not_import(stdlib())}
    named["a"].check()


def test_rules_put_in_a_list():
    held = []
    held.append(some.should().not_import(files("app/a.py")))
    held.extend(map(some.should().not_import, [files("app/a.py")]))
    for each in held:
        each.check()


def test_lost_to_an_exception_before_it_is_judged():
    with pytest.raises(ZeroDivisionError):
        rule = some.should().not_import(stdlib())
        1 / 0
        rule.check()
    with pytest.raises(NameError):
        some.should().not_import(stdlib()).because(no_such_name).check()


def test_judged_in_a_function_of_its_own():
    rule = some.should().not_import(files("app/a.py"))

    def judge():
        rule.check()

    judge()


def test_its_terminal_held():
    check = some.should().not_import(files("app/a.py")).check
    check()


def test_looked_at_and_not_judged():
    rule = some.should().not_import(stdlib()).rule(id="a/b")
    assert rule.id == "a/b" and rule.plan()
    assert some.should().not_import(stdlib()).plan()


def test_its_id_and_its_project_read():
    rule = some.should().not_import(stdlib()).rule(id="a/b")
    assert rule.id
    other = some.should().not_import(stdlib())
    assert other.project
    assert some.should().not_import(stdlib()).rule(id="a/b").id


def stopped(at_all=False):
    rule = some.should().not_import(stdlib())
    if at_all:
        pdb.set_trace()


def all_of_them():
    rule = some.should().not_import(stdlib())
    return builtins.locals()


def all_of_the_frames():
    rule = some.should().not_import(stdlib())
    return inspect.currentframe().f_locals


def test_read_with_every_name_of_its_function():
    stopped()
    all_of_them()["rule"].plan()
    all_of_the_frames()["rule"].id


def is_a_rule(held):
    try:
        held.check
    except AttributeError:
        return False
    return True


def has_a_check(held):
    held.check  # an AttributeError here, where it is no rule


def test_a_terminal_looked_up_to_see_that_it_is_there():
    assert is_a_rule(base) and not is_a_rule(some)
    has_a_check(base)
    with pytest.raises(AttributeError):
        has_a_check(some)
    for rule in [some.should().not_import(files("app/a.py"))]:
        rule.check  # fails early, where one is no rule
        rule.check()


def test_said_by_an_assert_that_fails():
    with pytest.raises(AssertionError):
        assert p is None, some.should().not_import(stdlib()).check


class TestUnit(unittest.TestCase):
    def setUp(self):
        self.rule = some.should().not_import(files("app/a.py"))

    def test_a(self):
        self.rule.check()
'''


def test_a_rule_its_text_hands_to_anything_is_left_alone(folder: pathlib.Path) -> None:
    # A module's rule, for whichever imports it: none does, and it is alive when the interpreter ends.
    (folder / "common.py").write_text(f"{HEAD}later = modules(p).should().not_import(stdlib())\n", encoding="utf-8")
    (folder / "test_held.py").write_text(HELD, encoding="utf-8")
    said = ran(folder, "-W", "error", "-m", "pytest", "-q", "-p", "no:cacheprovider", "test_held.py")
    assert re.search(r"^21 passed in", said, re.M), said
    (folder / "arch_rules.py").write_text(HELD, encoding="utf-8")
    said = ran(folder, "-m", "eess_py", "check", "arch_rules.py")
    assert "2 rules across 1 file · 0 failing" in said and said.endswith("exit 0"), said


def test_what_has_no_text_to_read_is_left_alone(folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    # A line typed at a prompt, whose value the prompt shows, and code made of a text: neither is a file's.
    said = subprocess.run([sys.executable, "-i", "-c", ""], cwd=folder, capture_output=True, text=True, input=(
        "from eess_py import modules, project, stdlib\nmodules(project('.')).should().not_import(stdlib())\n"))
    assert "ModulesRule(3 steps)" in said.stdout and "TypeError" not in said.stderr, said
    exec("modules(p).should().not_import(stdlib())", {"modules": modules, "p": project("."), "stdlib": stdlib})
