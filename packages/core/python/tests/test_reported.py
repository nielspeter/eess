"""The end of a rule (plan 0686, task 82): the kernel's terminal over the receipt a dialect's engine answered, on the one engine of
the process, whose run counts what every rule waived. Each test holds one way a rule that fails could be reported as one that
passes, or a finding be missed by whoever reads `violations()`."""

from __future__ import annotations

import json
import pathlib
from collections.abc import Callable, Mapping
from typing import Any

import eess_binding
import pytest

from eess import ArchConfigError, ArchRuleError, ArchWarning, EngineFault, Receipt, Refused, _engine
from eess.internal import Dialect, Element, Function, Reader, Terminals, Writing, host, preset, register_source_text


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture(autouse=True)
def nothing_registered(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(_engine, "_TEXTS", {})


def finding(line: int, message: str = "is broken", file: str = "/t/a.md", **more: object) -> dict[str, Any]:
    return {"rule": "things should hold", "element": f"thing {line}", "file": file, "line": line, "message": message, **more}


def receipt(*found: Mapping[str, Any], examined: object = 3) -> dict[str, Any]:
    return {"violations": [*found], "evidence": {"examined": examined}}


RULE = {"describe": "things should hold", "exclusions": []}


class Judges(Dialect):
    """A dialect whose engine answers a rule with `said`."""

    host = host({"haveDepth": "have_depth"})

    def __init__(self, said: Mapping[str, Any]) -> None:
        self._said = {"judged": True, **said}

    @property
    def engine(self) -> Any:
        return self

    def judge(self, _request: str) -> str:
        return json.dumps({"stdout": json.dumps(self._said), "stderr": "", "exit": 0})

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        return {"op": "judge", "plan": dict(plan)}

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        return "things should hold"


def rule(**said: object) -> Terminals:
    return Terminals(Judges(said), (("things", ()),))


TERMINALS: list[Callable[[Terminals], object]] = [Terminals.check, Terminals.warn, Terminals.violations]

# ---- an answer that lacks what a verdict rests on ---------------------------------------------------------------------------------


@pytest.mark.parametrize("terminal", TERMINALS)
@pytest.mark.parametrize("given", [
    pytest.param({"violations": []}, id="no evidence"),
    pytest.param({"violations": [], "evidence": None}, id="evidence of nothing"),
    pytest.param(receipt(examined=None), id="examined unknown"),
    pytest.param(receipt(examined="3"), id="examined a text"),
    pytest.param(receipt(examined=True), id="examined true"),
    pytest.param({"evidence": {"examined": 3}}, id="no findings"),
    pytest.param({"findings": [finding(1)], "evidence": {"examined": 3}}, id="findings by another name"),
    pytest.param(None, id="none"),
])
def test_a_receipt_without_its_evidence_is_no_verdict(terminal: Callable[[Terminals], object], given: object) -> None:
    with pytest.raises(EngineFault, match="not both what was found and how many elements were examined"):
        terminal(rule(receipt=given, rule=RULE))


@pytest.mark.parametrize("terminal", TERMINALS)
def test_a_receipt_without_its_rule_is_no_verdict(terminal: Callable[[Terminals], object]) -> None:
    with pytest.raises(EngineFault, match="neither its id nor what it excludes"):
        terminal(rule(receipt=receipt()))


@pytest.mark.parametrize("terminal", TERMINALS)
def test_a_rule_taken_for_misconfigured_is_refused_in_the_engines_words(terminal: Callable[[Terminals], object]) -> None:
    with pytest.raises(ArchConfigError, match="^have_depth: no such thing$") as refused:
        terminal(rule(refused="have_depth: no such thing"))
    assert (refused.value.reason, refused.value.subject) == ("rule-misconfigured", "things should hold")


@pytest.mark.parametrize("terminal", TERMINALS)
def test_a_rule_the_engine_does_not_judge_is_refused_in_its_words(terminal: Callable[[Terminals], object]) -> None:
    for said, words in (({"reason": "have_depth with no depth"}, "have_depth with no depth"), ({}, "the engine judged nothing")):
        with pytest.raises(Refused, match=words) as refused:
            terminal(rule(judged=False, **said))
        assert (refused.value.reason, refused.value.subject) == ("rule-kind-not-ported", "things should hold")


# ---- the findings the kernel names by their places --------------------------------------------------------------------------------


def test_a_finding_named_by_its_place_is_the_receipts() -> None:
    # Three alike are one run of the kernel's, and what it stamped on each is on each.
    named = {**RULE, "id": "a/b", "reason": "a reader needs it"}
    found = rule(receipt=receipt(finding(1), finding(2), finding(3, fix={"kind": "mine"})), rule=named).violations()
    assert [(one.line, one.rule_id, one.because) for one in found] == [(line, "a/b", "a reader needs it") for line in (1, 2, 3)]
    assert found.examined == 3 and found[2].data["fix"] == {"kind": "mine"}, "what the kernel does not read of a finding stays on it"
    # One in the middle is excluded, so what is left is two places apart.
    left = rule(receipt=receipt(finding(1), finding(2, "is meant"), finding(3)), rule={**named, "exclusions": [{"text": "thing 2"}]}).violations()
    assert [one.line for one in left] == [1, 3]


def test_the_kernels_own_finding_is_beside_the_receipts() -> None:
    unmet = {**RULE, "expectAllExcluded": True, "exclusions": [{"text": "thing 1"}]}
    found = rule(receipt=receipt(finding(1), finding(2)), rule=unmet).violations()
    assert found[0].line == 2, found


class Says:
    """The reporting engine, answering with these findings."""

    def __init__(self, *said: object, examined: object = 3) -> None:
        self.said, self.examined = [*said], examined

    def judge(self, _request: str) -> str:
        result = {"violations": self.said, "evidence": {"examined": self.examined}}
        return json.dumps({"stdout": json.dumps({"writes": [], "result": result, "threw": None}), "stderr": "", "exit": 0})


@pytest.mark.parametrize("said", [
    {"at": 2}, {"at": 1, "to": 3}, {"at": -1}, {"at": 1, "to": 1}, {"at": 0, "set": None}, {"at": 0, "but": 1}, {"at": "0"},
    {"violation": None}, {"violation": {}, "at": 0}, {}, None, 0,
], ids=json.dumps)
def test_a_place_that_is_none_of_the_receipts_is_a_fault(monkeypatch: pytest.MonkeyPatch, said: object) -> None:
    monkeypatch.setattr(_engine, "_REPORTER", Says({"at": 0}, said))
    with pytest.raises(EngineFault, match="names a finding by .* which is none of the 2 it was given"):
        rule(receipt=receipt(finding(1), finding(2)), rule=RULE).violations()


# ---- texts that are no files ------------------------------------------------------------------------------------------------------

WAIVED = "<!-- eess-exclude a/b: it is meant -->\nbroken\n"
NAMED = {**RULE, "id": "a/b"}


def test_a_text_is_waived_by_itself_and_never_by_a_file_at_its_path(tmp_path: pathlib.Path) -> None:
    root = tmp_path / "claimed"
    file = str(root / "a.md")
    # A folder that is not there is claimed, and is there when the rule is judged, with a file that waives the finding.
    register_source_text(str(root), {"a.md": "nothing\nbroken\n"})
    root.mkdir()
    (root / "a.md").write_text(WAIVED, encoding="utf-8")
    with pytest.raises(ArchRuleError):
        rule(receipt=receipt(finding(2, file=file)), rule=NAMED).check()


def test_a_finding_in_no_text_of_a_claimed_root_is_not_read_from_the_disk(tmp_path: pathlib.Path) -> None:
    root = tmp_path / "claimed"
    register_source_text(str(root), {"a.md": "nothing\n"})
    root.mkdir()
    (root / "b.md").write_text(WAIVED, encoding="utf-8")
    with pytest.raises(ArchRuleError, match="b.md"):
        rule(receipt=receipt(finding(2, file=str(root / "b.md"))), rule=NAMED).check()


def test_a_text_that_waives_a_finding_waives_it() -> None:
    texts = {"a.md": WAIVED, "b.md": "broken\n"}
    register_source_text("/a-text-corpus", texts)
    texts["a.md"] = "what the author writes in the dict later is in no corpus"
    rule(receipt=receipt(finding(2, file="/a-text-corpus/a.md")), rule=NAMED).check()
    with pytest.raises(ArchRuleError):
        rule(receipt=receipt(finding(1, file="/a-text-corpus/b.md")), rule=NAMED).check()


def test_a_registered_root_whose_text_is_not_sent_is_a_finding(monkeypatch: pytest.MonkeyPatch) -> None:
    # No rule gets here, for what is registered is sent: what the kernel says where it is not.
    register_source_text("/a-text-corpus", {"a.md": WAIVED})
    registry = {"registry": {"roots": [["/a-text-corpus", []]]}}
    monkeypatch.setattr(_engine, "_registry", lambda found: registry)
    with pytest.raises(ArchRuleError, match="/a-text-corpus"):
        rule(receipt=receipt(finding(2, file="/a-text-corpus/a.md")), rule=NAMED).check()


def test_what_the_kernel_takes_for_no_root_is_refused(tmp_path: pathlib.Path) -> None:
    register_source_text("/a-text-corpus", {"a.md": "one"})
    register_source_text("/a-text-corpus", {"a.md": "one"})  # the same texts again
    for root, texts in ((str(tmp_path), {"a.md": ""}), ("/a-text-corpus", {"a.md": "two"}), ("/a-text-corpus/b", {"a.md": ""}), ("a", {})):
        with pytest.raises(ArchConfigError) as refused:
            register_source_text(root, texts)
        assert (refused.value.reason, refused.value.subject) == ("texts-not-registered", root)
    assert _engine._TEXTS == {"/a-text-corpus": {"a.md": "one"}}


# ---- a preset -------------------------------------------------------------------------------------------------------------------------


def a_preset(options: Mapping[str, object] | None = None, **said: object) -> Receipt:
    dialect = Judges({"receipt": receipt(finding(1), finding(2)), **said})
    return preset(dialect, {"op": "judge"}, dialect.writing(), "a_preset", options or {})


@pytest.mark.parametrize("report", ["throw", "warn", "return"])
def test_a_preset_without_its_evidence_is_no_verdict(report: str) -> None:
    lacking: list[object] = [{"violations": []}, {"violations": [], "evidence": {"examined": None}}, None]
    for given in lacking:
        with pytest.raises(EngineFault, match="not both what was found and how many elements were examined"):
            a_preset({"report": report}, receipt=given)


def test_a_preset_the_engine_refuses_is_refused() -> None:
    with pytest.raises(ArchConfigError, match="^have_depth: no such thing$") as refused:
        a_preset({"report": "return"}, refused="have_depth: no such thing")
    assert (refused.value.reason, refused.value.subject) == ("rule-misconfigured", "a_preset")
    with pytest.raises(Refused, match="no preset of mine") as declined:
        a_preset({"report": "return"}, judged=False, reason="no preset of mine")
    assert declined.value.subject == "a_preset"


class Asks(Judges):
    """A dialect whose engine calls the first function of a preset's plan back about `a` and `b`, and then answers."""

    def __init__(self, said: Mapping[str, Any]) -> None:
        super().__init__(said)
        self.answered: list[Any] = []

    def judge_with(self, request: str, answering: Callable[[str], str]) -> str:
        self.answered.append(json.loads(answering(json.dumps({"fn": 0, "each": [["a"], ["b"]]}))))
        return self.judge(request)

    def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader | None:
        return Reader(lambda sent: Element(sent, "", 0, "one"), lambda sent: Element(sent, "letters.txt", 1, sent))


@pytest.mark.parametrize("report", ["throw", "warn", "return"])
def test_a_preset_asks_the_functions_its_plan_names_and_one_that_judged_nothing_refuses_it_at_every_door(report: str) -> None:
    # Plan 0686, task 120: a preset's function is asked as a rule's is, by the same dispatcher. Whatever the preset was to do with
    # its findings, a function that raised ends it by name: none of the doors hands back what was judged without it.
    def asked(key: Callable[[str], object]) -> tuple[Asks, Receipt]:
        dialect = Asks({"receipt": receipt()})
        writing = dialect.writing()
        plan = {"chain": [{"name": "aPreset", "args": [{"key": Function(key).in_plan(writing)}]}]}
        return dialect, preset(dialect, {"op": "judge"}, writing, "a_preset", {"report": report}, plan)

    dialect, held = asked(str.upper)
    assert dialect.answered == [{"values": ["A", "B"]}] and held == []
    for key, reason in ((lambda letter: {}[letter], "author-function-raised"), (lambda letter: 5, "author-function-answered-no-data"),
                        (lambda letter: exit(0), "author-function-raised")):
        with pytest.raises(ArchConfigError, match="the function .*, asked of `a` \\(letters.txt:1\\), so the rule judged nothing") as refused:
            asked(key)
        assert (refused.value.reason, refused.value.subject) == (reason, "a_preset")


def test_a_preset_without_its_plan_asks_the_engine_alone() -> None:
    # As eess-md's presets are judged: a function in one is the engine's to refuse by name.
    dialect = Asks({"receipt": receipt()})
    writing = dialect.writing()
    Function(str.upper).in_plan(writing)
    assert preset(dialect, {"op": "judge"}, writing, "a_preset", {"report": "return"}) == [] and dialect.answered == []


def test_a_preset_ends_as_it_is_asked_to() -> None:
    with pytest.raises(ArchRuleError, match=r"(?s)^a notice\n.*\[2 of 2\]") as failed:
        a_preset({"reason": "a reader needs it"}, stderr=["a notice"])
    assert [one.line for one in failed.value.violations] == [1, 2] and failed.value.reason == "a reader needs it"
    with pytest.warns(ArchWarning) as told:
        found = a_preset({"report": "warn"}, stderr=["a notice\n", "another"])
    assert [one.line for one in found] == [1, 2] and found.examined == 3
    assert [str(one.message).partition("\n")[0] for one in told] == ["a notice", "Architecture Violation [1 of 2]"]
    assert a_preset({"report": "return"}) == found
    with pytest.raises(ArchRuleError) as failed:
        a_preset({"format": "json"})
    assert json.loads(str(failed.value))["summary"]["total"] == 2
    # Of nothing, and declared so: the option is the kernel's, sent on.
    nothing = {"receipt": receipt(examined=0)}
    assert a_preset({"expectEmpty": True}, **nothing) == []


def test_a_preset_the_kernel_hands_back_without_what_it_examined_is_no_verdict(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(_engine, "_REPORTER", Says({"at": 0}, examined=None))
    with pytest.raises(EngineFault, match="not how many elements the rule examined"):
        a_preset({"report": "return"})


def test_what_a_preset_waived_is_in_the_runs_count() -> None:
    _engine.reset()
    a_preset({"report": "return"}, suppressions=[{"ruleId": "a/b", "file": "/t/a.md"}])
    run = {"version": "eess-plan/1", "dialect": "eess", "answers": 1, "op": "run", "run": "eess", "cwd": "/", "env": {}, "stdoutIsTerminal": False,
           "format": "terminal", "started": 0, "ruleFiles": [{"file": "rules.py", "builders": [{"receipt": receipt()}]}]}
    said = _engine.asked(_engine.reporter().judge, run, "the run")
    assert "1 finding suppressed by inline" in "".join(text for _, text in said["writes"]), said
    _engine.reset()


# ---- the engine that reports ------------------------------------------------------------------------------------------------------


def test_an_exclusion_that_waives_nothing_is_a_finding() -> None:
    with pytest.raises(ArchRuleError, match='This exclusion excludes nothing: "gone"'):
        rule(receipt=receipt(), rule={**NAMED, "exclusions": [{"text": "gone"}]}).check()


def test_a_report_is_coloured_as_the_authors_terminal_asks(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("FORCE_COLOR", "1")
    with pytest.raises(ArchRuleError, match="\x1b\\["):
        rule(receipt=receipt(finding(1)), rule=RULE).check()


def test_a_reporting_engine_that_faulted_says_what_is_lost_with_it(monkeypatch: pytest.MonkeyPatch) -> None:
    class BreaksOnce:
        """A handle whose engine faults once, and which has a new one then, as the real one's does: `a_run_after_a_fault_is_reported_and_counted_anew` in
        `native/crates/eess-seam/src/handles.rs` asks that of the handle itself."""

        def __init__(self) -> None:
            self.engine: eess_binding.Engine | None = None

        def judge(self, request: str) -> str:
            if self.engine is None:
                self.engine = eess_binding.Engine()
                return json.dumps({"fault": "panic", "detail": "planted", "at": "x.rs"})
            return self.engine.judge(request)

    monkeypatch.setattr(_engine, "_REPORTER", BreaksOnce())
    with pytest.raises(EngineFault, match="planted: this rule was not reported. The rules after it are, "
                                          "and the run's counts start again at none: what comments waived, what a diff hid, and the allowlists that nothing tested$"):
        rule(receipt=receipt(finding(1)), rule=RULE).check()
    with pytest.raises(ArchRuleError):
        rule(receipt=receipt(finding(1)), rule=RULE).check()
