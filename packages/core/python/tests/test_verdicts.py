"""The kernel's terminals for a dialect that is not eess-py (plan 0686, task 82; the review of its part a, finding 1): an answer
that is no terminal's is refused by name. A rule passes because the kernel's terminal said so, never because an answer lacks
what would have failed it (ADR-010, ADR-014)."""

from __future__ import annotations

import json
import os
from collections.abc import Callable, Mapping
from typing import Any

import eess_binding
import pytest

from eess import EngineFault, Refused
from eess.internal import Dialect, Terminals, Writing

#: A verdict of the kernel's terminal: it returned, with what it examined.
RETURNED = {"judged": True, "writes": [], "result": {"violations": [], "evidence": {"examined": 1}}, "threw": None}
TERMINALS: list[Callable[[Terminals], object]] = [Terminals.check, Terminals.warn, Terminals.violations]


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


class Markdown(Dialect):
    """eess-md's engine in the hook as it stands: it answers a rule with its findings, for it reads no `terminal`."""

    def __init__(self, text: str) -> None:
        self._engine = eess_binding.Engine()
        loaded = self._asked(op="load", root=None, walk=None, options={"roots": ["**/*.md"]}, texts={"a.md": text})
        self._asked(op="corpus", id="c", ticket=loaded["ticket"])

    def _asked(self, **body: Any) -> dict[str, Any]:
        said: dict[str, Any] = json.loads(eess_binding.parse(self._engine.judge(json.dumps(self._of(**body))))["stdout"])
        return said

    def _of(self, **body: Any) -> dict[str, Any]:
        return {"version": "eess-plan/1", "dialect": "eess-md", "answers": 1, "cwd": "/", **body}

    @property
    def engine(self) -> eess_binding.Engine:
        return self._engine

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        return self._of(op="judge", kind="rule", unfiltered=True, plan=dict(plan))

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        return None


@pytest.mark.parametrize("terminal", TERMINALS)
def test_an_engine_that_answers_no_terminal_is_no_pass(terminal: Callable[[Terminals], object]) -> None:
    broken = Terminals(Markdown("# A\n\n[x](gone.md)\n"), (("links", ({"corpus": "c"},)), ("should", ()), ("resolve", ())))
    with pytest.raises(EngineFault, match="no-verdict") as raised:
        terminal(broken)
    assert raised.value.fault == "no-verdict"


class Answers(Dialect):
    """A dialect whose engine ends its rules itself, and answers `said`, whatever it is asked."""

    ends = True

    def __init__(self, said: Mapping[str, Any]) -> None:
        self._said = said

    @property
    def engine(self) -> Any:
        return self

    def judge(self, _request: str) -> str:
        return json.dumps({"stdout": json.dumps(self._said), "stderr": "", "exitCode": 0})

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        return {"op": "rule", "plan": dict(plan)}

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        return None


def judged(said: Mapping[str, Any]) -> Terminals:
    return Terminals(Answers(said), (("rules", ()), ("rule", ({"id": "a/rule"},))))


def without(*keys: str, of: Mapping[str, Any] = RETURNED) -> dict[str, Any]:
    return {k: v for k, v in of.items() if k not in keys}


@pytest.mark.parametrize("terminal", TERMINALS)
@pytest.mark.parametrize("said", [
    pytest.param(without("threw", "result"), id="neither"),
    pytest.param(without("result"), id="no result"),
    pytest.param({**RETURNED, "result": None}, id="a result of nothing"),
    pytest.param({**RETURNED, "result": []}, id="a result that is a list"),
    pytest.param(without("threw"), id="not said whether it threw"),
    pytest.param({**RETURNED, "threw": {"violations": [], "reason": None}}, id="returned and threw"),
    pytest.param({**RETURNED, "result": {"evidence": {"examined": 1}}}, id="no list of findings"),
])
def test_an_answer_that_is_no_verdict_is_refused(terminal: Callable[[Terminals], object], said: dict[str, Any]) -> None:
    with pytest.raises(EngineFault, match="no-verdict"):
        terminal(judged(said))


@pytest.mark.parametrize("evidence", [None, {}, {"examined": None}, {"examined": "1"}, {"examined": True}])
def test_a_receipt_without_evidence_is_refused(evidence: object) -> None:
    said = {**RETURNED, "result": {"violations": [], "evidence": evidence}}
    with pytest.raises(EngineFault, match="no-verdict"):
        judged(said).violations()
    # `check()` hands no receipt back, and the kernel's says nothing of evidence there.
    judged(said).check()


def test_a_verdict_is_what_it_says() -> None:
    assert judged(RETURNED).check() is None  # type: ignore[func-returns-value]
    assert judged(RETURNED).violations().examined == 1


def test_what_violations_threw_is_raised() -> None:
    threw: dict[str, Any] = {"violations": [], "reason": "a configuration finding", "evidence": None}
    with pytest.raises(AssertionError, match="a configuration finding"):
        judged({**RETURNED, "result": None, "threw": threw}).violations()


def test_a_function_given_to_a_step_is_refused_in_the_dialects_words() -> None:
    # The kernel says that no plan writes one. What to write instead is a dialect's to say (eess-py: a dotted name).
    with pytest.raises(TypeError, match="^function is no value a plan writes$"):
        judged(RETURNED)._step("matching", without)

    class Named(Answers):
        def of_a_function(self, function: Callable[..., object]) -> str:
            return f": write the name of `{function.__name__}`"

    with pytest.raises(TypeError, match="^function is no value a plan writes: write the name of `without`$"):
        Terminals(Named(RETURNED), ())._step("matching", [without])


def test_a_refusal_that_names_its_reason_is_raised_by_it() -> None:
    # Under this host's own check of a function's answer, through the binding alone: the kernel refuses a match that is no flag
    # by the reason that says so, and Python raises it by that reason, as TypeScript's host does, and never as a rule that no
    # engine was built for.
    from eess._engine import judged

    plan = {"kind": "correspondence", "class": "CorrespondenceBuilder", "describe": {"rule": "c/x", "id": "c/x"}, "id": "c/x", "hooks": [],
            "left": {"label": "L", "ids": [0], "sourceEmpty": False}, "right": {"label": "R", "ids": [1], "sourceEmpty": False},
            "matchBy": True, "suggest": {"left": False, "right": False}, "checks": [{"check": "relations", "fn": 0}]}
    request = {"version": "eess-plan/1", "dialect": "eess", "answers": 1, "op": "rule", "cwd": os.getcwd(), "plan": plan}
    engine = eess_binding.Engine()
    with pytest.raises(Refused) as refused:
        judged(lambda text: engine.judge_with(text, lambda call: json.dumps({"values": ["yes"]})), request, "c/x")
    assert refused.value.reason == "value-not-data" and refused.value.subject == "c/x"
    assert refused.value.detail.startswith('a match that is neither true nor false: the text "yes". ')
    # One that names none keeps the reason it had.
    with pytest.raises(Refused) as unread:
        judged(engine.judge, {**request, "plan": {**plan, "kind": "table"}}, "c/x")
    assert unread.value.reason == "rule-kind-not-ported"

