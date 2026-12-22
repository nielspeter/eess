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
#: Each way of forgetting the terminal, as the body of a test; the line that writes the rule's last step is marked.
FORGOTTEN = {
    "no terminal": "modules(p).should().not_import(stdlib())  # <-",
    "no terminal, over lines": "(\n    modules(p)\n    .that().reside_in('app/**')\n    .should()\n    .not_import(  # <-\n        stdlib(),\n    )\n)",
    "a last step that is no condition": "modules(p).should().not_import(stdlib()).rule(id='a/b').because('så er æ en vej')  # <-",
    "steps of one name": "modules(p).should().not_import(stdlib()).excluding('a').excluding('b')  # <-",
    "names given with a star": "names = ['os.getenv']\n(\n    calls(p)  # <-\n    .should()\n    .not_call(*names)\n)",
    "check, not called": "modules(p).should().not_import(stdlib()).check  # <-",
    "check, asserted and not called": "assert modules(p).should().not_import(stdlib()).check  # <-",
    "a name never read": "rule = modules(p).should().not_import(stdlib())  # <-",
    "a typed name never read": "rule: Terminals = modules(p).should().not_import(stdlib())  # <-",
    "a name, and no terminal": "rule = modules(p).should().not_import(stdlib())  # <-\nrule",
    "a name, and check not called": "rule = modules(p).should().not_import(stdlib())  # <-\nrule.check",
    "a name, and check asserted": "rule = modules(p).should().not_import(stdlib())  # <-\nassert rule.check",
    "check, named and never called": "check = modules(p).should().not_import(stdlib()).check  # <-",
    "in a block": "if p:\n    for _ in range(2):\n        modules(p).should().not_import(stdlib())  # <-",
    "beside one that is judged": "(modules(p).should().not_import(files('app/a.py')).check())\nmodules(p).should().not_import(stdlib())  # <-",
    "in a function the test calls": "def layers():\n    modules(p).should().not_import(stdlib())  # <-\nlayers()",
    "no condition": "modules(p).that().reside_in('app/**')  # <-",
    "no condition after should": "modules(p).that().reside_in('app/**').should()  # <-",
}


@pytest.fixture
def folder(tmp_path: pathlib.Path) -> pathlib.Path:
    (tmp_path / "app").mkdir()
    (tmp_path / "app/a.py").write_text("X = 1\n", encoding="utf-8")
    (tmp_path / "app/b.py").write_text("import os\n", encoding="utf-8")
    return tmp_path


def ran(folder: pathlib.Path, *args: str) -> str:
    done = subprocess.run([sys.executable, *args], cwd=folder, capture_output=True, text=True, env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1"})
    return f"{done.stdout}{done.stderr}\nexit {done.returncode}"


def written(bodies: dict[str, str]) -> tuple[str, list[int]]:
    """A test file of one test for each body, and the line each marks."""
    text = HEAD
    for n, body in enumerate(bodies.values()):
        text += f"\n\ndef test_{n}():\n" + "".join(f"    {line}\n" for line in body.splitlines())
    return text, [n for n, line in enumerate(text.splitlines(), 1) if "# <-" in line]


def test_each_way_of_forgetting_it_fails_on_the_authors_line(folder: pathlib.Path) -> None:
    text, lines = written(FORGOTTEN)
    (folder / "test_arch.py").write_text(text, encoding="utf-8")
    said = ran(folder, "-m", "pytest", "-q", "-p", "no:cacheprovider", "--tb=line", "test_arch.py")
    # `--tb=line` names the last line pytest shows of each failure: the author's, and none of eess-py's.
    failed = re.findall(r"test_arch\.py:(\d+): TypeError: (.*)$", said, re.M)
    assert [int(line) for line, _ in failed] == lines and len(lines) == len(FORGOTTEN), said
    assert f"{len(FORGOTTEN)} failed" in said and "passed" not in said, said
    words = dict(zip(FORGOTTEN, (message for _, message in failed), strict=True))
    assert "end it with `.check()`" in words["no terminal"] and "this chain is no rule yet" in words["no condition"], words


def test_the_remedy_it_states_clears_it(folder: pathlib.Path) -> None:
    rule = "modules(p).should().not_import(stdlib())"
    (folder / "test_arch.py").write_text(written({
        "checked": f"with pytest.raises(AssertionError, match='app/b.py'):\n    {rule}.check()",
        "held": f"with pytest.raises(AssertionError, match='app/b.py'):\n    for rule in rules_of([{rule}]):\n        rule.check()",
        "not meant to be judged": f"_rule = {rule}",
    })[0], encoding="utf-8")
    assert "3 passed" in ran(folder, "-m", "pytest", "-q", "-p", "no:cacheprovider", "test_arch.py")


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
    assert 'script.py", line 2, in <module>' in said and "nothing judges this rule" in said and said.endswith("exit 1"), said
    # A rule beside `RULES`, not in it: `eess check` judged the others, and was green.
    (folder / "arch_rules.py").write_text(
        f"{head}from eess_py import files\n{rule}\nRULES = [modules(project('.')).should().not_import(files('app/a.py'))]\n", encoding="utf-8")
    said = ran(folder, "-m", "eess_py", "check", "arch_rules.py")
    assert "nothing judges this rule" in said and "(at arch_rules.py:3)" in said and said.endswith("exit 1"), said


#: A test file whose rules are each handed to something, some of them never judged: none is told of.
HELD = HEAD + '''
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
    assert re.search(r"^17 passed in", said, re.M), said
    (folder / "arch_rules.py").write_text(HELD, encoding="utf-8")
    said = ran(folder, "-m", "eess_py", "check", "arch_rules.py")
    assert "2 rules across 1 file · 0 failing" in said and said.endswith("exit 0"), said


def test_what_has_no_text_to_read_is_left_alone(folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    # A line typed at a prompt, whose value the prompt shows, and code made of a text: neither is a file's.
    said = subprocess.run([sys.executable, "-i", "-c", ""], cwd=folder, capture_output=True, text=True, input=(
        "from eess_py import modules, project, stdlib\nmodules(project('.')).should().not_import(stdlib())\n"))
    assert "ModulesRule(3 steps)" in said.stdout and "TypeError" not in said.stderr, said
    exec("modules(p).should().not_import(stdlib())", {"modules": modules, "p": project("."), "stdlib": stdlib})
