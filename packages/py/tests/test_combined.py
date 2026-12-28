"""`and_()`, `or_()` and `not_()` over predicates the rule's author wrote (plan 1068), through the doors an author has. The kernel
judges each combination (ADR-025 clause 17), in three values (ADR-021): a "no" decides `and_`, a "yes" decides `or_`, and what is left
that cannot be judged is a cause of the element, which nothing waives. A function is asked as one alone is asked, in the order written,
once of an element, and not at all after the one that decided."""

from __future__ import annotations

import json
import pathlib
import subprocess
import sys
import textwrap
from collections.abc import Callable

import eess_binding
import pytest

import eess_py
from eess_py import (
    ArchConfigError,
    ArchRuleError,
    CannotJudge,
    Function,
    Predicate,
    and_,
    define_condition,
    define_predicate,
    each,
    functions,
    not_,
    or_,
    project,
)
from eess_py._builder import FunctionsRule

FLAGS = '''\
def fetch(name: str, force: bool = False) -> str:
    return name


def fetch_by_keyword(name: str, *, force: bool = False) -> str:
    return name


class Store:
    def load(self, dry: bool) -> None: ...
'''

Test = Callable[[Function], bool]

CANNOT = "no way to tell"


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture(autouse=True)
def app(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    (tmp_path / "app").mkdir()
    (tmp_path / "app" / "flags.py").write_text(FLAGS, encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    return tmp_path


def fetches(function: Function) -> bool:
    return function.name.startswith("fetch")


def takes_a_flag_by_place(function: Function) -> bool:
    return any(param.annotation == "bool" and param.kind == "positional-or-keyword" for param in function.params)


def is_a_method(function: Function) -> bool:
    return function.in_class


def yes(function: Function) -> bool:
    return True


def no_of_a_method(function: Function) -> bool:
    return not function.in_class


def cannot_of_a_method(function: Function) -> bool:
    if function.in_class:
        raise CannotJudge(CANNOT)
    return True


FETCH = define_predicate("fetch", fetches)
BY_PLACE = define_predicate("take a flag by place", takes_a_flag_by_place)
METHOD = define_predicate("are methods", is_a_method)


def kept(predicate: Predicate[Function]) -> FunctionsRule:
    """A rule that finds each function `predicate` keeps."""
    return functions(project()).that().satisfy(predicate).should().satisfy(define_condition("be left out", each(lambda _: False, "is kept")))


def names(rule: FunctionsRule, message: str = "is kept") -> list[str]:
    return [found.element for found in rule.violations() if found.message == message]


def of(*tests: Test) -> list[Predicate[Function]]:
    return [define_predicate(test.__name__.replace("_", " "), test) for test in tests]


# ---- the three are eess-py's own words, and say what they keep ------------------------------------------------------------------


def test_the_three_are_offered_by_the_dialect_an_author_installed() -> None:
    assert {"and_", "or_", "not_"} <= set(eess_py.__all__)


@pytest.mark.parametrize(("predicate", "keeps", "says"), [
    (and_(FETCH, BY_PLACE), ["fetch"], "fetch and take a flag by place"),
    (and_(FETCH, not_(BY_PLACE)), ["fetch_by_keyword"], "fetch and not (take a flag by place)"),
    (or_(METHOD, not_(BY_PLACE)), ["fetch_by_keyword", "Store.load"], "are methods or not (take a flag by place)"),
    (not_(FETCH), ["Store.load"], "not (fetch)"),
    (not_(or_(METHOD, and_(FETCH, BY_PLACE))), ["fetch_by_keyword"], "not (are methods or fetch and take a flag by place)"),
    (and_(FETCH), ["fetch", "fetch_by_keyword"], "fetch"),
])
def test_a_combination_keeps_what_it_says_and_the_rule_says_it(predicate: Predicate[Function], keeps: list[str], says: str) -> None:
    rule = kept(predicate)
    assert names(rule) == keeps
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    assert f"functions that {says} should be left out" in str(failed.value), failed.value


def test_a_rule_file_with_the_three_is_judged_by_eess_check_as_by_check(app: pathlib.Path) -> None:
    (app / "rules.py").write_text(textwrap.dedent('''
        from eess_py import Function, and_, define_predicate, functions, not_, or_, project


        def fetches(function: Function) -> bool:
            return function.name.startswith("fetch")


        def takes_a_flag_by_place(function: Function) -> bool:
            return any(param.annotation == "bool" and param.kind == "positional-or-keyword" for param in function.params)


        def is_a_method(function: Function) -> bool:
            return function.in_class


        FETCH = define_predicate("fetch", fetches)
        BY_PLACE = define_predicate("take a flag by place", takes_a_flag_by_place)
        METHOD = define_predicate("are methods", is_a_method)

        RULES = [
            functions(project()).that().reside_in("app/**").and_().satisfy(and_(FETCH, not_(BY_PLACE))).should().not_exist().rule(id="app/by-keyword"),
            functions(project()).that().reside_in("app/**").and_().satisfy(or_(METHOD, BY_PLACE)).should().not_exist().rule(id="app/either"),
            functions(project()).that().reside_in("app/**").and_().satisfy(not_(or_(FETCH, METHOD))).should().not_exist().rule(id="app/neither"),
        ]
    '''), encoding="utf-8")
    environment = {"PATH": "/usr/bin:/bin", "NO_COLOR": "1", "PYTHONPATH": str(app)}
    ran = subprocess.run([sys.executable, "-m", "eess", "check", "--format", "json", "rules.py"],
                         cwd=app, capture_output=True, text=True, env=environment)
    found = [(one["ruleId"], one["element"]) for one in json.loads(ran.stdout)["violations"]]
    assert ran.returncode == 1, ran.stdout + ran.stderr
    assert found == [("app/by-keyword", "fetch_by_keyword"), ("app/either", "fetch"), ("app/either", "Store.load")], ran.stdout + ran.stderr
    by_check = subprocess.run([sys.executable, "-c", textwrap.dedent('''
        from eess_py import ArchRuleError
        from rules import RULES

        for rule in RULES:
            try:
                rule.check()
            except ArchRuleError:
                print(rule.id, "fails")
            else:
                print(rule.id, "passes")
    ''')], cwd=app, capture_output=True, text=True, env=environment)
    assert by_check.stdout.splitlines() == ["app/by-keyword fails", "app/either fails", "app/neither passes"], by_check.stdout + by_check.stderr


# ---- three values ----------------------------------------------------------------------------------------------------------------


@pytest.mark.parametrize(("combined", "keeps", "undecided"), [
    # A "no" decides `and_`, whichever comes first, and a "yes" decides `or_`.
    (lambda: and_(*of(cannot_of_a_method, no_of_a_method)), ["fetch", "fetch_by_keyword"], []),
    (lambda: and_(*of(no_of_a_method, cannot_of_a_method)), ["fetch", "fetch_by_keyword"], []),
    (lambda: or_(*of(cannot_of_a_method, yes)), ["fetch", "fetch_by_keyword", "Store.load"], []),
    (lambda: or_(*of(yes, cannot_of_a_method)), ["fetch", "fetch_by_keyword", "Store.load"], []),
    # Where no answer decides, what cannot be judged is a cause of the element.
    (lambda: and_(*of(cannot_of_a_method, yes)), ["fetch", "fetch_by_keyword"], ["Store.load"]),
    (lambda: and_(*of(yes, cannot_of_a_method)), ["fetch", "fetch_by_keyword"], ["Store.load"]),
    (lambda: or_(*of(cannot_of_a_method, no_of_a_method)), ["fetch", "fetch_by_keyword"], ["Store.load"]),
    (lambda: or_(*of(fetches, cannot_of_a_method)), ["fetch", "fetch_by_keyword"], ["Store.load"]),
    # "Not" of what cannot be judged cannot be judged, at any depth.
    (lambda: not_(*of(cannot_of_a_method)), [], ["Store.load"]),
    (lambda: not_(not_(*of(cannot_of_a_method))), ["fetch", "fetch_by_keyword"], ["Store.load"]),
    (lambda: or_(*of(fetches), not_(*of(cannot_of_a_method))), ["fetch", "fetch_by_keyword"], ["Store.load"]),
    (lambda: and_(not_(*of(cannot_of_a_method)), *of(no_of_a_method)), [], []),
])
@pytest.mark.filterwarnings("ignore::eess_py.ArchWarning")
def test_what_a_predicate_cannot_judge_is_combined_in_three_values(
        combined: Callable[[], Predicate[Function]], keeps: list[str], undecided: list[str]) -> None:
    rule = kept(combined())
    assert (names(rule), names(rule, CANNOT)) == (keeps, undecided)
    if undecided:
        with pytest.raises(ArchRuleError, match=CANNOT):
            rule.excluding("Store.load", CANNOT).check()  # and nothing waives it


def test_each_predicate_that_cannot_judge_an_element_is_a_cause_of_its_own() -> None:
    def first(function: Function) -> bool:
        raise CannotJudge(f"the first cannot tell of {function.name}")

    def second(function: Function) -> bool:
        raise CannotJudge(f"the second cannot tell of {function.name}")

    found = kept(and_(*of(first, second))).violations()
    assert [one.message for one in found if one.element == "fetch"] == ["the first cannot tell of fetch", "the second cannot tell of fetch"]


# ---- how a function is asked -----------------------------------------------------------------------------------------------------


def test_a_function_is_asked_in_the_order_written_and_not_after_the_one_that_decided() -> None:
    asked: list[str] = []

    def logged(name: str, test: Test) -> Predicate[Function]:
        def one(function: Function) -> bool:
            asked.append(f"{name}({function.name})")
            return test(function)
        return define_predicate(name, one)

    def reads_its_flag(function: Function) -> bool:
        return function.params[1].annotation == "bool"  # which a function of one parameter has none of

    assert names(kept(and_(logged("fetches", fetches), logged("flag", reads_its_flag)))) == ["fetch", "fetch_by_keyword"]
    assert asked == ["fetches(fetch)", "flag(fetch)", "fetches(fetch_by_keyword)", "flag(fetch_by_keyword)", "fetches(load)"]
    asked.clear()
    assert names(kept(or_(logged("method", is_a_method), logged("fetches", fetches)))) == ["fetch", "fetch_by_keyword", "Store.load"]
    assert asked == ["method(fetch)", "fetches(fetch)", "method(fetch_by_keyword)", "fetches(fetch_by_keyword)", "method(load)"]


def test_a_function_is_asked_once_of_an_element_however_often_the_combination_names_it() -> None:
    asked: list[str] = []

    def remembers(function: Function) -> bool:
        asked.append(function.name)
        return len(asked) < 4  # one that is asked again answers otherwise

    mine = define_predicate("are mine", remembers)
    assert names(kept(or_(and_(mine, not_(mine)), and_(mine, mine)))) == ["fetch", "fetch_by_keyword", "Store.load"]
    assert asked == ["fetch", "fetch_by_keyword", "load"]


def raises(function: Function) -> bool:
    raise KeyError(function.name)


def leaves(function: Function) -> bool:
    sys.exit(0)


def answers_nothing(function: Function) -> bool:
    return None  # type: ignore[return-value]


def answers_a_text(function: Function) -> bool:
    return "yes"  # type: ignore[return-value]


def catches_its_own(function: Function) -> bool:
    try:
        return cannot_of_a_method(function)
    except:  # noqa: E722 - what an author writes
        return True


@pytest.mark.parametrize("combine", [
    lambda mine: and_(mine, *of(yes)), lambda mine: and_(*of(yes), mine), lambda mine: or_(mine, *of(yes)),
    lambda mine: or_(*of(is_a_method), mine), lambda mine: not_(mine), lambda mine: and_(*of(yes), not_(or_(mine))),
], ids=["and, first", "and, last", "or, first", "or, last", "not", "nested"])
@pytest.mark.parametrize(("test", "reason", "says"), [
    (raises, "author-function-raised", r'the predicate "raises" \(`raises`\) raised KeyError: .*asked of `fetch` \(app/flags.py:1\), so the rule judged nothing'),
    (leaves, "author-function-raised", r'the predicate "leaves" \(`leaves`\) raised SystemExit: 0.*so the rule judged nothing'),
    (answers_nothing, "author-function-answered-no-bool", r'the predicate "answers nothing" \(`answers_nothing`\) answered None.*so the rule judged nothing'),
    (answers_a_text, "author-function-answered-no-bool", r'the predicate "answers a text" \(`answers_a_text`\) answered \'yes\' \(str\).*so the rule judged nothing'),
])
def test_a_function_that_raises_or_answers_no_bool_ends_the_rule_in_each_combination(
        combine: Callable[[Predicate[Function]], Predicate[Function]], test: Test, reason: str, says: str) -> None:
    [mine] = of(test)
    rule = kept(combine(mine))
    for door in (rule.check, rule.violations, rule.warn):
        with pytest.raises(ArchConfigError, match=says) as refused:
            door()
        assert refused.value.reason == reason


@pytest.mark.filterwarnings("ignore::eess_py.ArchWarning")
def test_a_cannot_judge_that_a_function_caught_counts_inside_a_combination_too() -> None:
    rule = kept(or_(*of(catches_its_own, no_of_a_method)))
    assert (names(rule), names(rule, CANNOT)) == (["fetch", "fetch_by_keyword"], ["Store.load"])


# ---- what is written ---------------------------------------------------------------------------------------------------------------


def test_the_plan_holds_the_tree_as_typescript_writes_it_and_the_engine_is_sent_one_predicate() -> None:
    rule = functions(project()).that().satisfy(and_(FETCH, not_(BY_PLACE))).and_().satisfy(METHOD).should().have_type_hints()
    fetch = {"host": 0, "as": "predicate", "description": "fetch"}
    by_place = {"host": 1, "as": "predicate", "description": "take a flag by place"}
    kernel = "@nielspeter/eess"
    assert [step["args"] for step in rule.plan()["chain"] if step["name"] == "satisfy"] == [
        [{"chain": [{"name": "and", "from": kernel, "args": [fetch, {"chain": [{"name": "not", "from": kernel, "args": [by_place]}]}]}]}],
        [{"host": 2, "as": "predicate", "description": "are methods"}]]
    assert [step["args"] for step in rule.request()["plan"]["chain"] if step["name"] == "satisfy"] == [
        [{"host": 0, "as": "predicate", "description": "fetch and not (take a flag by place)"}],
        [{"host": 1, "as": "predicate", "description": "are methods"}]]


def test_what_is_no_predicate_is_refused_where_it_is_written() -> None:
    with pytest.raises(TypeError, match=r"`first` takes a `Predicate`, and was given a function: write `define_predicate\("):
        and_(lambda function: True)  # type: ignore[arg-type]
    with pytest.raises(TypeError, match="`predicate` takes a `Predicate`, and was given a function"):
        not_(fetches)  # type: ignore[arg-type]
    with pytest.raises(TypeError, match="`predicates` takes a `Predicate`, and was given Condition"):
        or_(FETCH, define_condition("be mine", each(fetches, "is not")))  # type: ignore[arg-type]
