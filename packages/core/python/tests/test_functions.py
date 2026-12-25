"""What the runtime answers an engine that calls a function of the author's (plan 0686, task 117), for a dialect that is none of
eess's: the runtime knows the call and the plan's form of a function, and the dialect what an element is."""

from __future__ import annotations

import json
from collections.abc import Callable, Mapping
from typing import Any

import pytest

from eess import Condition, EngineFault, Predicate, Refused, define_condition, define_predicate
from eess.internal import Dialect, Element, Terminals, Writing, each

VERDICT = {"judged": True, "writes": [], "result": {"violations": [], "evidence": {"examined": 1}}, "threw": None}


class Letters(Dialect):
    """A dialect of letters, whose engine makes `calls` and then answers that the rule holds."""

    ends = True

    def __init__(self, *calls: Mapping[str, Any]) -> None:
        self.calls = calls
        self.asked: list[dict[str, Any]] = []
        self.answers: list[Any] = []

    @property
    def engine(self) -> Any:
        return self

    def judge(self, request: str) -> str:
        raise AssertionError("a rule with functions of its author's is judged with them")

    def judge_with(self, request: str, host: Callable[[str], str]) -> str:
        self.asked = json.loads(request)["plan"]["chain"]
        self.answers = [json.loads(host(json.dumps(call))) for call in self.calls]
        return json.dumps({"stdout": json.dumps(VERDICT)})

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        return {"plan": plan}

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        return None

    def element(self, sent: Mapping[str, Any]) -> Element:
        return Element(sent["letter"], "alphabet.txt", sent["line"], sent["letter"].upper())


def rule(letters: Dialect) -> Terminals:
    vowel: Predicate[str] = define_predicate("are vowels", lambda letter: letter in "aeiou")
    early: Condition[str] = define_condition("come early", each(lambda letter: letter < "f", "comes late"))
    return Terminals(letters, (("letters", ()), ("that", ()), ("satisfy", (vowel,)), ("should", ()), ("satisfy", (early,))))


def test_a_function_is_asked_by_its_number_of_what_the_dialect_reads() -> None:
    sent = [{"letter": letter, "line": line} for line, letter in enumerate("abe", 1)]
    letters = Letters({"call": "test", "fn": 0, "elements": sent}, {"call": "test", "fn": 1, "elements": [{"letter": "u", "line": 21}]})
    rule(letters).check()
    assert letters.answers == [{"values": [True, False, True]}, {"values": [False]}]
    assert [step["args"] for step in letters.asked if step["name"] == "satisfy"] == [
        [{"host": 0, "as": "predicate", "description": "are vowels"}],
        [{"host": 1, "as": "condition", "description": "come early", "each": "comes late"}]]


def test_a_call_the_runtime_does_not_know_is_a_fault_and_never_an_answer() -> None:
    with pytest.raises(EngineFault, match='host-call-not-known.*the engine called for "evaluate"'):
        rule(Letters({"call": "evaluate", "fn": 1, "elements": []})).check()


def test_the_engine_of_a_dialect_that_reads_no_element_says_itself_that_it_judges_none() -> None:
    class Mute(Letters):
        element = Dialect.element

        def judge(self, request: str) -> str:
            return json.dumps({"stdout": json.dumps({"judged": False, "reason": "a function of the author's"})})

    with pytest.raises(Refused, match="a function of the author's"):
        rule(Mute()).check()
    with pytest.raises(NotImplementedError, match="Mute reads no element that its engine sends"):
        Mute().element({"letter": "a", "line": 1})
