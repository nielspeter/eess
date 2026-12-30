"""A predicate and a condition the rule's author wrote, over `calls` (plan 1069): what a call is given is asked of a record of its
arguments, which function it calls of eess-py's own filter, and a finding names the call as every other rule over calls does."""

from __future__ import annotations

import json
import pathlib
import subprocess
import sys
from collections.abc import Callable
from typing import Literal

import eess_binding
import pytest

from eess_py import (
    ArchConfigError,
    ArchRuleError,
    Argument,
    Call,
    CannotJudge,
    and_,
    calls,
    define_condition,
    define_predicate,
    each,
    not_,
    project,
)
from eess_py._builder import CallsRule

#: Five calls of `subprocess.run` that do not say `check=`, under each name the file gives it; two that do; one that hands on what no text
#: of the file says; another function of the same name; and a decorator that is a name alone.
RUNS = '''\
import functools
import subprocess
import subprocess as sp
from subprocess import run
from subprocess import run as start

subprocess.run(["ls"])
sp.run(["ls"], capture_output=True)
run(
    ["ls"],
    text=True)
start(*["ls"])
subprocess.run(args=["check"], input="check=True")
subprocess.run(["ls"], check=True)
run(["ls"], text=True, check=not True)


@functools.cache
def hands_on(**more):
    return subprocess.run(["ls"], **more)


class Runner:
    def run(self, cmd): ...


Runner().run("ls")
'''

RULE_FILE = '''\
from eess_py import Call, CannotJudge, calls, define_condition, each, project


def says_check(call: Call) -> bool:
    if any(argument.name == "check" for argument in call.arguments):
        return True
    if any(argument.kind == "var-keyword" for argument in call.arguments):
        raise CannotJudge("its keywords come from `**`")
    return False


RULES = [
    calls(project()).that().call("subprocess.run")
    .should().satisfy(define_condition("say `check=`", each(says_check, "does not say `check=`")))
    .rule(id="process/says-check"),
]
'''

NO, UNKNOWN = "does not say `check=`", "its keywords come from `**`"
FOUND = [("subprocess.run", 7, NO), ("sp.run", 8, NO), ("run", 9, NO), ("start", 12, NO), ("subprocess.run", 13, NO),
         ("subprocess.run", 20, UNKNOWN)]

Test = Callable[[Call], bool]


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture(autouse=True)
def app(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    (tmp_path / "app").mkdir()
    (tmp_path / "app" / "runs.py").write_text(RUNS, encoding="utf-8")
    (tmp_path / "rules.py").write_text(RULE_FILE, encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    return tmp_path


def says_check(call: Call) -> bool:
    if any(argument.name == "check" for argument in call.arguments):
        return True
    if any(argument.kind == "var-keyword" for argument in call.arguments):
        raise CannotJudge("its keywords come from `**`")
    return False


def over_runs(test: Test, said: str = "is not mine") -> CallsRule:
    return calls(project()).that().call("subprocess.run").should().satisfy(define_condition("be mine", each(test, said)))


def test_every_call_that_does_not_say_check_is_a_finding_and_one_nobody_can_judge_is_named() -> None:
    rule = over_runs(says_check, NO)
    found = rule.violations()
    assert sorted((f.line, f.element, f.message) for f in found) == [(line, element, message) for element, line, message in FOUND]
    assert {pathlib.Path(f.file) for f in found} == {pathlib.Path("app/runs.py").resolve()}
    assert found.examined == 8
    with pytest.raises(ArchRuleError, match=r"app/runs\.py:20 — subprocess\.run"):
        rule.check()


def test_the_command_says_the_same(app: pathlib.Path) -> None:
    ran = subprocess.run([sys.executable, "-m", "eess", "check", "--format", "json", "rules.py"],
                         cwd=app, capture_output=True, text=True, env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1"})
    assert ran.returncode == 1 and "Traceback" not in ran.stderr, ran.stdout + ran.stderr
    said = json.loads(ran.stdout)["violations"]
    assert sorted((v["line"], v["element"], v["message"]) for v in said) == [(line, element, message) for element, line, message in FOUND]


def test_what_a_call_cannot_be_judged_for_is_waived_by_nothing() -> None:
    for waived in (over_runs(says_check).excluding("subprocess.run"), over_runs(says_check).excluding("subprocess.run", "sp.run", "run", "start")):
        with pytest.raises(ArchRuleError, match=r"its keywords come from `\*\*`"):
            waived.check()


def test_a_record_holds_what_the_file_writes_in_its_order(app: pathlib.Path) -> None:
    (app / "app" / "runs.py").write_text('store.fetch("clerk", *rest, ﬁn=ROLE,\n    by=(1,\n        2), **more)\n', encoding="utf-8")
    seen: list[Call] = []

    def sees(call: Call) -> bool:
        seen.append(call)
        return True

    calls(project()).should().satisfy(define_condition("be mine", each(sees, "is not mine"))).check()
    (call,) = seen
    given: list[tuple[str | None, Literal["positional", "keyword", "var-positional", "var-keyword"], str]] = [
        (None, "positional", '"clerk"'), (None, "var-positional", "rest"), ("fin", "keyword", "ROLE"), ("by", "keyword", "(1,\n        2)"),
        (None, "var-keyword", "more")]
    assert call.arguments == tuple(Argument(name=name, kind=kind, value=value) for name, kind, value in given)
    assert (call.path, call.line, pathlib.Path(call.file)) == ("app/runs.py", 1, pathlib.Path("app/runs.py").resolve())


def test_eess_pys_own_filter_comes_first_wherever_it_stands_and_a_call_is_asked_about_once() -> None:
    asked: list[int] = []

    def mine(call: Call) -> bool:
        asked.append(call.line)
        return True

    predicate = define_predicate("are mine", mine)
    calls(project()).that().satisfy(predicate).and_().call("subprocess.run").and_().satisfy(predicate).should().not_exist().violations()
    assert asked == [7, 8, 9, 12, 13, 14, 15, 20]


def test_a_predicate_keeps_the_calls_it_answers_true_for() -> None:
    given_nothing = define_predicate("are given nothing", lambda call: not call.arguments)
    found = calls(project()).that().satisfy(given_nothing).should().not_exist().violations()
    # The decorator that is a name alone, and what `Runner()` makes: `Runner().run("ls")` is a call of its own.
    assert sorted((f.line, f.element) for f in found) == [(18, "functools.cache"), (27, "Runner")]


def test_predicates_over_calls_are_combined_as_any_are() -> None:
    by_place = define_predicate("are given something by its place", lambda call: any(one.kind == "positional" for one in call.arguments))
    checks = define_predicate("say `check=`", says_check)
    rule = calls(project()).that().call("subprocess.run").satisfy(and_(by_place, not_(checks))).should().not_exist()
    found = rule.violations()
    assert [f.message for f in found if f.line == 20] == [UNKNOWN]
    assert sorted(f.line for f in found) == [7, 8, 9, 20]


@pytest.mark.parametrize(("test", "says"), [
    (lambda call: len(call.arguments), r"answered 1, .* of `a call` \(app/runs\.py:7\)"),
    (lambda call: call.keywords, r"AttributeError.*'Call' object has no attribute 'keywords'.* of `a call` \(app/runs\.py:7\)"),
])
def test_a_function_that_did_not_finish_refuses_the_rule_and_says_where_the_call_is(test: Test, says: str) -> None:
    with pytest.raises(ArchConfigError, match=says):
        over_runs(test).check()
