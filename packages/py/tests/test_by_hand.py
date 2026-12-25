"""A predicate and a condition the rule's author wrote, over `functions` (plan 0686, task 117), through the doors an author has:
what they answer judges the rule, and nothing else they do is a verdict. A function that raises, leaves the process, skips the test or
answers what is no answer refuses the rule by name; one that cannot judge an element says so, and nothing waives that."""

from __future__ import annotations

import functools
import gc
import json
import pathlib
import subprocess
import sys
import textwrap
import unittest
import warnings
from collections.abc import Callable
from typing import Any

import eess_binding
import pytest

from eess_py import (
    ArchConfigError,
    ArchRuleError,
    ArchWarning,
    CannotJudge,
    Condition,
    Finding,
    Function,
    Predicate,
    define_condition,
    define_predicate,
    each,
    functions,
    project,
)
from eess_py._builder import FunctionsRule

FLAGS = '''\
import functools


@functools.cache
def fetch(name: str, force: bool = False) -> str:
    return name


def fetch_by_keyword(name: str, *, force: bool = False) -> str:
    return name


class Store:
    def load(self, dry: "bool") -> None: ...
'''

Test = Callable[[Function], bool]


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture(autouse=True)
def app(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    (tmp_path / "app").mkdir()
    (tmp_path / "app" / "flags.py").write_text(FLAGS, encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    return tmp_path


def takes_no_flag_by_place(function: Function) -> bool:
    return not any(param.annotation == "bool" and param.kind == "positional-or-keyword" for param in function.params)


def in_filter(test: Test, words: str = "are mine") -> FunctionsRule:
    return functions(project()).that().satisfy(define_predicate(words, test)).should().have_type_hints()


def in_condition(test: Test, words: str = "be mine") -> FunctionsRule:
    return functions(project()).should().satisfy(define_condition(words, each(test, "is not mine")))


#: What a rule says of a function is the same wherever it stands in the rule.
PLACES = pytest.mark.parametrize("judged_by", [in_filter, in_condition])


# ---- what a function answers judges the rule -----------------------------------------------------------------------------------


def test_a_condition_says_what_it_found_at_each_function_it_answers_false_for() -> None:
    rule = functions(project()).that().are_public().should().satisfy(
        define_condition("take flags by keyword", each(takes_no_flag_by_place, "takes a `bool` by place")))
    found = rule.violations()
    assert [(f.element, f.line, f.message) for f in found] == [("fetch", 4, "takes a `bool` by place")]
    assert found.examined == 3
    with pytest.raises(ArchRuleError, match=r"functions that are public should take flags by keyword"):
        rule.check()


def test_a_predicate_keeps_what_it_answers_true_for() -> None:
    rule = functions(project()).that().satisfy(define_predicate("take a flag", lambda function: not takes_no_flag_by_place(function)))
    assert rule.should().have_type_hints().violations().examined == 1
    assert rule.and_().reside_in("app/**").should().have_type_hints().violations().examined == 1


def test_a_record_holds_what_the_file_writes() -> None:
    seen: list[Function] = []

    def sees(function: Function) -> bool:
        seen.append(function)
        return True

    in_condition(sees).check()
    fetch, _, load = seen
    assert (fetch.qualname, fetch.line, fetch.path, fetch.is_async, fetch.in_class) == ("fetch", 4, "app/flags.py", False, False)
    assert [(p.name, p.kind, p.annotation, p.has_default) for p in load.params] == [
        ("self", "positional-or-keyword", None, False), ("dry", "positional-or-keyword", '"bool"', False)]
    assert load.in_class and load.returns == "None" and pathlib.Path(load.file) == pathlib.Path("app/flags.py").resolve()


def test_the_engines_filters_come_first_and_a_function_is_asked_once_of_each_element() -> None:
    asked: list[str] = []

    def mine(function: Function) -> bool:
        asked.append(function.name)
        return True

    functions(project()).that().satisfy(define_predicate("are mine", mine)).and_().are_methods().should().have_type_hints().violations()
    assert asked == ["load"]


def test_a_plan_numbers_a_rules_functions_in_its_order_and_a_chain_starts_several_rules() -> None:
    mine, yours = define_predicate("are mine", bool), define_predicate("are yours", bool)
    base = functions(project()).that().satisfy(mine)
    condition: Condition[Function] = define_condition("be short", each(bool, "is long"))
    plan = base.and_().satisfy(yours).and_().satisfy(mine).should().satisfy(condition).plan()
    assert [step["args"] for step in plan["chain"] if step["name"] == "satisfy"] == [
        [{"host": 0, "as": "predicate", "description": "are mine"}], [{"host": 1, "as": "predicate", "description": "are yours"}],
        [{"host": 2, "as": "predicate", "description": "are mine"}],
        [{"host": 3, "as": "condition", "description": "be short", "each": "is long"}]]
    assert base.should().satisfy(condition).plan()["chain"][-1]["args"][0]["host"] == 1


def test_a_function_may_judge_a_rule_of_the_same_project() -> None:
    def judges(function: Function) -> bool:
        return not functions(project()).that().reside_in(function.path).should().have_type_hints().violations()

    p = project()
    rule = functions(p).should().satisfy(define_condition("be judged", each(judges, "is not")))
    rule.check()
    # The inner one's own refusal is what the outer function raised.
    with pytest.raises(ArchConfigError, match=r"raised ArchConfigError: the predicate \"are none\""):
        in_condition(lambda function: bool(in_filter(lambda _: None, "are none").violations())).check()  # type: ignore[arg-type, return-value]


# ---- a rule that examined nothing, and what cannot be judged --------------------------------------------------------------------


def test_a_predicate_that_keeps_nothing_reds_the_rule_and_is_named() -> None:
    with pytest.raises(ArchRuleError) as raised:
        in_filter(lambda function: False, "are nobody's").check()
    assert "are nobody's" in str(raised.value), raised.value


def test_a_predicate_that_keeps_nothing_beside_what_it_cannot_judge_reds_the_rule() -> None:
    def cannot(function: Function) -> bool:
        if function.in_class:
            raise CannotJudge("no way to tell")
        return False

    found = in_filter(cannot, "are nobody's").violations()
    assert [(f.element, f.line) for f in found if f.message == "no way to tell"] == [("Store.load", 14)], found
    with pytest.raises(ArchRuleError, match="are nobody's"):
        in_filter(cannot, "are nobody's").check()


def helper(function: Function) -> bool:
    raise CannotJudge(f"its default is computed; see {function.name}")


def by_a_careless_helper(function: Function) -> bool:
    try:
        return helper(function)
    except Exception:
        return True


def by_a_bare_except(function: Function) -> bool:
    try:
        return helper(function)
    except:  # noqa: E722 - what an author writes
        return True


@PLACES
@pytest.mark.parametrize("test", [helper, by_a_careless_helper, by_a_bare_except])
@pytest.mark.filterwarnings("ignore::eess_py.ArchWarning")
def test_what_a_function_cannot_judge_is_said_whole_at_its_element_and_nothing_waives_it(
        app: pathlib.Path, judged_by: Callable[[Test], FunctionsRule], test: Test) -> None:
    (app / "app" / "flags.py").write_text("# eess-exclude mine/rule: not today\ndef fetch(): ...\n", encoding="utf-8")
    rule = judged_by(test).excluding("fetch").rule(id="mine/rule")
    (found,) = [f for f in rule.violations() if "computed" in f.message]
    assert (found.element, found.line, found.message) == ("fetch", 2, "its default is computed; see fetch")
    for judge in (rule.check, rule.warn):
        with pytest.raises(ArchRuleError, match="its default is computed; see fetch"):
            judge()


def test_a_helper_that_catches_every_exception_does_not_catch_that_a_function_cannot_judge() -> None:
    # As the author's own test of the function sees it, where no rule asks.
    function = Function(name="f", qualname="f", is_async=False, in_class=False, params=(), returns=None, file="a.py", path="a.py", line=1)
    with pytest.raises(CannotJudge, match="its default is computed; see f"):
        by_a_careless_helper(function)


def test_what_a_function_could_not_judge_is_forgotten_with_its_element() -> None:
    def only_the_first(function: Function) -> bool:
        return by_a_bare_except(function) if function.name == "fetch" else True

    assert [f.element for f in in_condition(only_the_first).violations()] == ["fetch"]


# ---- what a function does otherwise is no verdict -------------------------------------------------------------------------------


def raises(error: BaseException) -> Test:
    def test(function: Function) -> bool:
        raise error

    return test


def fails_an_assert(function: Function) -> bool:
    assert function.name == "other", "no other"
    return True


def misses_a_key(function: Function) -> bool:
    return {"name": True}[function.name]


def skips(function: Function) -> bool:
    pytest.skip("later")


RAISED: list[tuple[Test, str]] = [
    (misses_a_key, r"`misses_a_key`\) raised KeyError: 'fetch' \(at .*test_by_hand\.py:\d+\), asked of `fetch` \(app/flags\.py:4\)"),
    (lambda function: function.lines < 3,  # type: ignore[attr-defined]
     r"raised AttributeError: 'Function' object has no attribute 'lines'\. Did you mean"),
    (fails_an_assert, "raised AssertionError: no other"),
    (raises(SystemExit(0)), "raised SystemExit: 0"),
    (skips, "raised Skipped: later"),
    (raises(unittest.SkipTest("later")), "raised SkipTest: later"),
    (raises(StopIteration()), "raised StopIteration: "),
    (raises(GeneratorExit()), "raised GeneratorExit: "),
    (raises(ArchConfigError("no")), "raised ArchConfigError: no"),
]


@PLACES
@pytest.mark.parametrize(("test", "says"), RAISED)
def test_whatever_a_function_raises_refuses_the_rule_by_name(judged_by: Callable[[Test], FunctionsRule], test: Test, says: str) -> None:
    rule = judged_by(test).rule(id="mine/rule")
    for judge in (rule.check, rule.warn, rule.violations):
        with pytest.raises(ArchConfigError, match=says) as raised:
            judge()
        assert (raised.value.reason, raised.value.subject) == ("author-function-raised", "mine/rule")
        assert raised.value.__cause__ is not None and "so the rule judged nothing" in str(raised.value)


async def is_public(function: Function) -> bool:
    return not function.name.startswith("_")


def forgets_to_return(function: Function) -> bool:  # type: ignore[return]
    function.name.startswith("_")


ANSWERED: list[tuple[Any, str]] = [
    (forgets_to_return, r"`forgets_to_return`\) answered None, as a function does that ends without a `return`, asked of `fetch`"),
    (lambda function: function.name, r"answered 'fetch' \(str\), which is neither True nor False"),
    (lambda function: 1, r"answered 1 \(int\), which is neither"),
    (lambda function: [], r"answered \[\] \(list\), which is neither"),
    (is_public, r"`is_public`\) answered a coroutine, for it is an `async def`, which nothing awaits here: write it as a plain `def`"),
]


@PLACES
@pytest.mark.parametrize(("test", "says"), ANSWERED)
def test_an_answer_that_is_neither_true_nor_false_refuses_the_rule(judged_by: Callable[[Test], FunctionsRule], test: Test, says: str) -> None:
    with pytest.raises(ArchConfigError, match=says) as raised:
        judged_by(test).check()
    assert raised.value.reason == "author-function-answered-no-bool"


def test_python_says_nothing_of_a_coroutine_beside_the_refusal() -> None:
    with warnings.catch_warnings(record=True) as said:
        warnings.simplefilter("always")
        with pytest.raises(ArchConfigError):
            in_filter(is_public, "are public").check()  # type: ignore[arg-type]  # mypy says so where it is written
        gc.collect()
    assert [str(warning.message) for warning in said] == []


class Rules:
    def is_mine(self, function: Function) -> bool:
        raise LookupError("none")


class IsMine:
    def __call__(self, function: Function) -> bool:
        raise LookupError("none")


def is_named(name: str, function: Function) -> bool:
    if function.name == "load":
        raise LookupError("none")
    return function.name == name


@pytest.mark.parametrize(("test", "called"), [
    (Rules().is_mine, "`Rules.is_mine`"),
    (functools.partial(is_named, "fetch"), "`is_named` in a `functools.partial`"),
    (IsMine(), "an object of the class `IsMine`"),
    (lambda function: {}[function], "the lambda at "),
    (raises(LookupError("none")), "`test`"),
])
def test_a_function_is_called_what_its_author_calls_it(test: Test, called: str) -> None:
    with pytest.raises(ArchConfigError) as raised:
        in_filter(test, "are mine").check()
    assert f'the predicate "are mine" ({called}' in str(raised.value) and "test_by_hand.py:" in str(raised.value), raised.value


class Named:
    def __init__(self, name: str) -> None:
        self.name = name

    def names(self, function: Function) -> bool:
        return function.name == self.name


@pytest.mark.parametrize("test", [Named("load").names, functools.partial(Named.names, Named("load")), lambda function: function.name == "load"])
def test_a_method_a_partial_and_a_lambda_judge_as_a_function_does(test: Test) -> None:
    found = functions(project()).that().satisfy(define_predicate("are loads", test)).should().satisfy(
        define_condition("take none", each(lambda function: not function.params, "takes some"))).violations()
    assert [f.element for f in found] == ["Store.load"] and found.examined == 1


def test_ctrl_c_goes_through_as_it_is_and_the_project_judges_after() -> None:
    p = project()
    with pytest.raises(KeyboardInterrupt):
        functions(p).that().satisfy(define_predicate("are slow", raises(KeyboardInterrupt()))).should().have_type_hints().check()
    assert functions(p).should().have_type_hints().violations().examined == 3


# ---- the runners ----------------------------------------------------------------------------------------------------------------

RULE_FILE = '''\
import sys
import unittest
import warnings

import pytest
from eess_py import Function, define_condition, define_predicate, each, functions, project


def fails(function: Function) -> bool:
    %s
    return True


p = project(".")
RULES = [
    functions(p).that().satisfy(define_predicate("are mine", fails)).should().have_type_hints().rule(id="mine/filter"),
    functions(p).should().satisfy(define_condition("be mine", each(fails, "is not"))).rule(id="mine/condition"),
    functions(p).that().are_methods().should().satisfy(define_condition("be there", each(bool, "is not"))).rule(id="mine/green"),
]
'''
LEAVES = ['raise KeyError("x")', "assert not function", "sys.exit(0)", 'pytest.skip("later")', 'raise unittest.SkipTest("later")',
          'pytest.xfail("known")', "return None"]


@pytest.mark.parametrize("does", LEAVES)
def test_no_runner_passes_or_skips_a_rule_whose_function_left(app: pathlib.Path, does: str) -> None:
    (app / "rules.py").write_text((RULE_FILE % does).replace("each(bool,", "each(lambda _: True,"), encoding="utf-8")
    (app / "test_rules.py").write_text(textwrap.dedent('''
        import pytest
        from eess_py import rules_of, rules_test
        from rules import RULES

        test_made = rules_test(RULES)


        @pytest.mark.parametrize("rule", rules_of(RULES), ids=lambda rule: rule.id)
        def test_by_hand(rule):
            rule.check()
    '''), encoding="utf-8")
    environment = {"PATH": "/usr/bin:/bin", "NO_COLOR": "1", "PYTHONPATH": str(app)}
    ran = subprocess.run([sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "test_rules.py"],
                         cwd=app, capture_output=True, text=True, env=environment)
    assert ran.returncode == 1 and "4 failed, 2 passed in" in ran.stdout, ran.stdout + ran.stderr
    ran = subprocess.run([sys.executable, "-m", "eess", "check", "--format", "json", "rules.py"],
                         cwd=app, capture_output=True, text=True, env=environment)
    said = json.dumps(json.loads(ran.stdout)) + ran.stderr
    assert ran.returncode == 1 and said.count("so the rule judged nothing") == 2 and "Traceback" not in said, said


# ---- what is refused where it is written -----------------------------------------------------------------------------------------


def whole(elements: list[Function], context: object) -> list[Finding]:
    return []


@pytest.mark.parametrize(("write", "raised", "says"), [
    (lambda: functions(project()).should().satisfy(define_condition("be mine", whole)),
     ArchConfigError, r"judges one element at a time here: write `define_condition\(\"…\", each\(test, "),
    (lambda: define_condition("be mine", "is not"),  # type: ignore[arg-type]
     TypeError, r"define_condition\(\) takes what it is called in the rule's sentence, a text, and then the function"),
    (lambda: each("is not", takes_no_flag_by_place),  # type: ignore[arg-type]
     TypeError, r"each\(\) takes a function of one element, and then what a finding says"),
    (lambda: each(bool, " "), ValueError, r"each\(\) was given no words for its findings"),
    (lambda: CannotJudge(""), ValueError, "was given none"),
    (lambda: functions(project()).that().satisfy(takes_no_flag_by_place),  # type: ignore[arg-type]
     TypeError, r"`predicate` takes a `Predicate`, and was given a function: write `define_predicate\(\"what it says\", …\)`"),
    (lambda: functions(project()).that().satisfy(define_condition("be", each(bool, "is not"))),  # type: ignore[arg-type]
     TypeError, "`predicate` takes a `Predicate`, and was given Condition"),
    (lambda: functions(project()).should().satisfy(define_predicate("are", bool)),  # type: ignore[arg-type]
     TypeError, "`condition` takes a `Condition`, and was given Predicate"),
    (lambda: functions(project()).that().satisfy("are mine"),  # type: ignore[arg-type]
     TypeError, 'takes a `Predicate`, and was given "are mine"'),
])
def test_what_no_rule_can_ask_is_refused_where_it_is_written(write: Callable[[], object], raised: type[Exception], says: str) -> None:
    with pytest.raises(raised, match=says):
        write()


def test_a_predicate_and_a_condition_show_what_they_are() -> None:
    mine: Predicate[Function] = define_predicate("are mine", takes_no_flag_by_place)
    assert repr(mine) == 'Predicate({"host": 0, "as": "predicate", "description": "are mine"})'
    assert repr(each(takes_no_flag_by_place, "is not")) == "each(`takes_no_flag_by_place`, 'is not')"
    assert "are mine" in repr(functions(project()).that().satisfy(mine))


def test_a_warned_rule_names_what_was_not_asked_of_its_author() -> None:
    with pytest.warns(ArchWarning, match="is not mine"):
        in_condition(lambda function: False).warn()
