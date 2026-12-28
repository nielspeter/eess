"""What the runtime answers an engine that calls a function of the author's (plan 0686, tasks 117 and 85), for a dialect that is none of
eess's: the runtime knows the call and the plan's form of a function, and the dialect what an element is."""

from __future__ import annotations

import concurrent.futures
import dataclasses
import inspect
import json
import multiprocessing
import pickle
import re
from collections.abc import Callable, Mapping
from typing import Any

import eess
import pytest

from eess import (ArchConfigError, ArchRuleError, CannotJudge, Condition, ConditionContext, EngineFault, Finding, Predicate, Refused, and_,
                  define_condition, define_predicate, each, not_, or_)
from eess.internal import Combining, Dialect, Element, Function, Made, Reader, Terminals, Unread, Value, Writing, seen_in_part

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


@pytest.mark.parametrize(("call", "says"), [
    ({"call": "columns", "fn": 1, "elements": []}, 'the engine called for "columns"'),
    ({"call": "test", "fn": 2, "elements": []}, "the engine named the function 2, and the rule holds 2"),
    ({"call": "test", "fn": True, "elements": []}, "the engine named the function true"),
    ({"call": "test", "fn": 0}, "has no list of elements"),
    # Each function is called as what the plan says it is: a condition of one element has no findings of a whole selection's form,
    # and neither of the two is a plain function.
    ({"call": "evaluate", "fn": 0, "elements": [], "context": {"rule": "r"}}, "it is no condition"),
    ({"call": "apply", "fn": 1, "args": [["a"]]}, "it is no plain function"),
])
def test_a_call_the_runtime_does_not_know_is_a_fault_and_never_an_answer(call: dict[str, Any], says: str) -> None:
    with pytest.raises(EngineFault, match=f"host-call-not-known.*{says}"):
        rule(Letters(call)).check()


LETTERS = [{"letter": letter, "line": line} for line, letter in enumerate("abe", 1)]
CONTEXT = {"rule": "letters should come early", "ruleId": "letters/early", "because": "it is so", "unknown": 1}


def test_a_condition_of_one_element_answers_an_evaluate_with_a_finding_for_each_false() -> None:
    # eess-md's engine and the kernel's rules ask a condition for its findings (`evaluate`), where eess-py's asks one element at a time.
    letters = Letters({"call": "evaluate", "fn": 1, "elements": [*LETTERS, {"letter": "u", "line": 21}], "context": CONTEXT})
    rule(letters).check()
    finding = {"rule": "letters should come early", "element": "U", "file": "alphabet.txt", "line": 21, "message": "comes late"}
    assert letters.answers == [{"violations": [finding], "keys": [["rule", "element", "file", "line", "message"]]}]


def over(evaluate: Callable[[list[str], ConditionContext], Any], *calls: Mapping[str, Any]) -> tuple[Letters, Terminals]:
    letters = Letters(*calls)
    whole: Condition[str] = define_condition("be few", evaluate)
    return letters, Terminals(letters, (("letters", ()), ("should", ()), ("satisfy", (whole,))))


def test_a_condition_over_the_selection_is_given_the_records_and_the_context_and_answers_findings() -> None:
    given: list[Any] = []

    def few(found: list[str], context: ConditionContext) -> list[Finding]:
        given.append((found, context))
        return [Finding(rule=context["rule"], element=found[-1], file="alphabet.txt", line=3, message="one too many", suggestion="drop it")]

    letters, written = over(few, {"call": "evaluate", "fn": 0, "elements": LETTERS, "context": CONTEXT})
    written.check()
    assert given == [(["a", "b", "e"], {"rule": "letters should come early", "rule_id": "letters/early", "because": "it is so"})]
    assert letters.answers == [{
        "violations": [{"rule": "letters should come early", "element": "e", "file": "alphabet.txt", "line": 3, "message": "one too many", "suggestion": "drop it"}],
        "keys": [["rule", "element", "file", "line", "message", "suggestion"]]}]


async def later(found: list[str], context: ConditionContext) -> list[Finding]:
    return []


def cannot(*_: object) -> Any:
    raise CannotJudge("who knows")


@pytest.mark.parametrize(("evaluate", "reason", "says"), [
    (lambda found, context: None, "author-function-answered-no-findings", "answered None"),
    (lambda found, context: "none", "author-function-answered-no-findings", "answered 'none'"),
    (lambda found, context: [{"message": "a dict"}], "author-function-answered-no-findings", "answered .*a dict"),
    (lambda found, context: [Finding(rule="r", element="e", file="f", line="3", message="m")], "author-function-answered-no-findings", "no text or no line"),  # type: ignore[arg-type]
    (later, "author-function-answered-no-findings", "a coroutine"),
    (lambda found, context: found[9], "author-function-raised", "raised IndexError"),
    (lambda found, context: exit(0), "author-function-raised", "raised SystemExit"),
    # No finding of a whole selection says "not judged": a rule that would pass over it is refused.
    (cannot, "cannot-judge-not-taken", 'raised CannotJudge\\("who knows"\\)'),
])
def test_a_condition_that_answers_no_findings_refuses_the_rule_and_never_passes(evaluate: Any, reason: str, says: str) -> None:
    _, written = over(evaluate, {"call": "evaluate", "fn": 0, "elements": LETTERS, "context": CONTEXT})
    with pytest.raises(ArchConfigError, match=f'the condition "be few".*{says}.*so the rule judged nothing') as refused:
        written.check()
    assert refused.value.reason == reason


def keyed(key: Any, *calls: Mapping[str, Any], reader: Reader | None = None) -> tuple[Letters, Terminals]:
    class Keyed(Letters):
        def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader | None:
            return reader or super().reader(plan, writing)

    letters = Keyed(*calls)
    return letters, Terminals(letters, (("letters", ()), ("should", ()), ("beUniqueBy", (Function(key),))))


def test_a_plain_function_is_called_once_for_each_list_of_arguments_and_answers_data() -> None:
    letters, written = keyed(lambda letter, times=1: letter.upper() * times, {"call": "apply", "fn": 0, "args": [["a"], ["b", 2]]})
    written.check()
    assert letters.answers == [{"values": ["A", "BB"], "tagged": True}]
    # An argument is what the dialect reads of it: an element as its record.
    reading = Reader(Letters().element, lambda sent: sent["letter"] if isinstance(sent, dict) else sent)
    letters, written = keyed(lambda letter: [letter, None, True], {"call": "apply", "fn": 0, "args": [[LETTERS[2]]]}, reader=reading)
    written.check()
    assert letters.answers == [{"values": [["e", None, True]], "tagged": True}]


@pytest.mark.parametrize(("key", "reason", "says"), [
    (lambda letter: 5, "author-function-answered-no-data", "answered 5 \\(int\\)"),
    (lambda letter: 0.5, "author-function-answered-no-data", "answered 0.5"),
    (lambda letter: {letter}, "author-function-answered-no-data", "answered {'a'}"),
    (lambda letter: object(), "author-function-answered-no-data", "answered <object"),
    (lambda letter: letter.nope, "author-function-raised", "raised AttributeError"),
    (lambda: "none", "author-function-raised", "raised TypeError"),
    (cannot, "cannot-judge-not-taken", "raised CannotJudge"),
])
def test_a_plain_function_that_answers_no_data_refuses_the_rule(key: Any, reason: str, says: str) -> None:
    _, written = keyed(key, {"call": "apply", "fn": 0, "args": [["a"]]})
    with pytest.raises(ArchConfigError, match=f"the function .*{says}.*so the rule judged nothing") as refused:
        written.check()
    assert refused.value.reason == reason


def test_a_cannot_judge_is_a_cause_only_where_the_dialect_says_its_engine_makes_a_finding_of_it() -> None:
    def vowel(letter: str) -> bool:
        if letter == "y":
            raise CannotJudge("sometimes")
        return letter in "aeiou"

    def letters_of(causes: bool) -> tuple[Letters, Terminals]:
        class Sometimes(Letters):
            def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader | None:
                return Reader(self.element, causes=lambda call: causes)

        letters = Sometimes({"call": "test", "fn": 0, "elements": [{"letter": "y", "line": 25}, {"letter": "a", "line": 1}]})
        return letters, Terminals(letters, (("letters", ()), ("that", ()), ("satisfy", (define_predicate("are vowels", vowel),)), ("should", ()), ("exist", ())))

    letters, written = letters_of(True)
    written.check()
    assert letters.answers == [{"values": [[{"file": "alphabet.txt", "line": 25, "element": "Y", "message": "sometimes"}], True]}]
    letters, written = letters_of(False)
    with pytest.raises(ArchConfigError, match='the predicate "are vowels".*CannotJudge\\("sometimes"\\).*asked of `Y`') as refused:
        written.check()
    assert refused.value.reason == "cannot-judge-not-taken"


@dataclasses.dataclass(frozen=True, slots=True)
class Letter:
    """A record as a dialect generates one: `line` is known of every letter, `sound` only of one that was read whole."""

    line: int
    sound: str


class Partly(Letters):
    """A dialect whose engine sends a letter it could not read whole by its line alone."""

    def element(self, sent: Mapping[str, Any]) -> Element:
        letter = object.__new__(seen_in_part(Letter))
        object.__setattr__(letter, "line", sent["line"])
        if "letter" in sent:
            object.__setattr__(letter, "sound", sent["letter"])
        return Element(letter, "alphabet.txt", sent["line"], sent.get("letter", "?"))

    def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader | None:
        return Reader(self.element, lambda sent: self.element(sent).record if isinstance(sent, dict) else sent)


UNREAD: list[dict[str, Any]] = [{"line": 3}, {"letter": "a", "line": 1}]


def test_a_function_is_asked_of_what_is_known_of_an_element_and_has_no_answer_where_it_reads_more() -> None:
    # The review of pull request 453, B1: an element the engine could not read whole was answered `null` before its function was
    # asked, so a filter that reads only where it stands could not leave it out, and the rule failed whatever the function said.
    def early(letter: Letter) -> bool:
        return letter.line < 2

    def voiced(letter: Letter) -> bool:
        return letter.sound in "aeiou"

    for test, answers in ((early, [False, True]), (voiced, [None, True])):
        letters = Partly({"call": "test", "fn": 0, "elements": UNREAD})
        kept: Predicate[Letter] = define_predicate("are kept", test)
        Terminals(letters, (("letters", ()), ("that", ()), ("satisfy", (kept,)), ("should", ()), ("exist", ()))).check()
        assert letters.answers == [{"values": answers}]
    assert isinstance(Partly().element(UNREAD[0]).record, Letter) and "read in part" in repr(Partly().element(UNREAD[0]).record)
    # No `Exception`: a helper that catches those lets it through, as it does `CannotJudge`.
    assert not issubclass(Unread, Exception)
    with pytest.raises(AttributeError, match="no attribute 'nope'"):
        getattr(Partly().element(UNREAD[0]).record, "nope")  # noqa: B009 - a name the record does not have


def test_a_plain_function_that_reads_more_than_is_known_answers_no_value_and_a_condition_refuses_the_rule() -> None:
    # The same review, S1: `Unread` came out of a plain function as a fault of the rule file, with no words.
    letters = Partly({"call": "apply", "fn": 0, "args": [[UNREAD[0]], [UNREAD[1]]]})
    Terminals(letters, (("letters", ()), ("should", ()), ("beUniqueBy", (Function(lambda letter: letter.sound),)))).check()
    assert letters.answers == [{"values": [{"$unknown": True}, "a"], "tagged": True}]
    one: Condition[Letter] = define_condition("be voiced", each(lambda letter: letter.sound in "aeiou", "is not"))
    whole: Condition[Letter] = define_condition("be voiced", lambda found, context: [] if all(letter.sound for letter in found) else [])
    for condition, of in ((one, " asked of `\\?` \\(alphabet.txt:3\\)"), (whole, "")):
        letters = Partly({"call": "evaluate", "fn": 0, "elements": UNREAD, "context": CONTEXT})
        with pytest.raises(ArchConfigError, match=f'the condition "be voiced".*read a field of an element that eess could not read whole.*{of}') as refused:
            Terminals(letters, (("letters", ()), ("should", ()), ("satisfy", (condition,)))).check()
        assert refused.value.reason == "unread-element-read"
    # One that reads only what is known is answered.
    line: Condition[Letter] = define_condition("be early", each(lambda letter: letter.line < 2, "is late"))
    letters = Partly({"call": "evaluate", "fn": 0, "elements": UNREAD, "context": CONTEXT})
    Terminals(letters, (("letters", ()), ("should", ()), ("satisfy", (line,)))).check()
    assert [one["line"] for one in letters.answers[0]["violations"]] == [3]


def test_an_unread_is_an_answer_only_of_the_record_the_function_was_handed_for_this_call() -> None:
    # The second review of pull request 453, B2: any `Unread` was answered `null`, whichever element was asked about, and an engine
    # reads `null` of an element it read whole as "not selected": the element left the rule, and nothing said so.
    kept: list[Letter] = []

    def keeps(letter: Letter) -> bool:
        kept.append(letter)
        return True

    Terminals(Partly({"call": "test", "fn": 0, "elements": UNREAD[:1]}), (("letters", ()), ("that", ()), ("satisfy", (define_predicate("are kept", keeps),)), ("should", ()), ("exist", ()))).check()

    def raises(letter: Letter) -> bool:
        raise Unread("sound")

    def reads_another(letter: Letter) -> bool:
        return kept[0].sound == "a"

    def reads_the_same_from_an_earlier_call(letter: Letter) -> bool:
        kept.append(letter)
        return len(kept) < 3 or kept[1].sound == "a"

    key = Function(lambda letter: kept[0].sound)
    whole: Condition[Letter] = define_condition("be voiced", lambda found, context: [] if kept[0].sound else [])
    places: list[tuple[str, tuple[Any, ...], dict[str, Any]]] = [
        ("the predicate", (("that", ()), ("satisfy", (define_predicate("are voiced", test),)), ("should", ()), ("exist", ())), {"call": "test", "fn": 0, "elements": [UNREAD[0], UNREAD[0], UNREAD[1]]})
        for test in (raises, reads_another, reads_the_same_from_an_earlier_call)]
    places.append(("the condition", (("should", ()), ("satisfy", (define_condition("be voiced", each(reads_another, "is not")),))), {"call": "evaluate", "fn": 0, "elements": UNREAD, "context": CONTEXT}))
    places.append(("the condition", (("should", ()), ("satisfy", (whole,))), {"call": "evaluate", "fn": 0, "elements": UNREAD, "context": CONTEXT}))
    places.append(("the function", (("should", ()), ("beUniqueBy", (key,))), {"call": "apply", "fn": 0, "args": [[UNREAD[1]], [UNREAD[0]]]}))
    for role, steps, call in places:
        del kept[1:]
        with pytest.raises(ArchConfigError, match=f"{role}.*raised Unread: sound.*so the rule judged nothing") as refused:
            Terminals(Partly(call), (("letters", ()), *steps)).check()
        assert refused.value.reason == "author-function-raised"


class Wordless(Exception):
    def __str__(self) -> str:
        raise RuntimeError("no words")


def wordless(letter: str) -> bool:
    raise Wordless


def test_an_error_whose_own_words_raise_is_told_by_its_kind() -> None:
    letters = Letters({"call": "test", "fn": 0, "elements": LETTERS})
    with pytest.raises(ArchConfigError, match="raised Wordless, whose own words could not be read") as refused:
        Terminals(letters, (("letters", ()), ("that", ()), ("satisfy", (define_predicate("are fine", wordless),)), ("should", ()), ("exist", ()))).check()
    assert refused.value.reason == "author-function-raised"


def test_a_cannot_judge_that_is_caught_counts_on_the_functions_own_thread_alone() -> None:
    # What `CannotJudge`'s doc says, both halves (the same review, S3): a bare `except:` does not unsay one, and one raised and
    # caught in a thread the function started is not seen.
    def here(letter: str) -> bool:
        try:
            cannot(letter)
        except BaseException:  # noqa: BLE001 - what the doc says of a bare `except:`
            pass
        return True

    def elsewhere(letter: str) -> bool:
        with concurrent.futures.ThreadPoolExecutor(1) as pool:
            try:
                pool.submit(cannot, letter).result()
            except BaseException:  # noqa: BLE001
                pass
        return True

    for test, answer in ((here, [{"file": "alphabet.txt", "line": 1, "element": "A", "message": "who knows"}]), (elsewhere, True)):
        letters = Letters({"call": "test", "fn": 0, "elements": LETTERS[:1]})
        Terminals(letters, (("letters", ()), ("that", ()), ("satisfy", (define_predicate("are fine", test),)), ("should", ()), ("exist", ()))).check()
        assert letters.answers == [{"values": [answer]}]
    assert "in the thread the function is called on" in (CannotJudge.__doc__ or "")


def _fails() -> None:
    raise ArchRuleError("letters should come early\n  U comes late", [Finding(rule="r", element="U", file="alphabet.txt", line=21, message="comes late")], "violations")


def test_a_rule_that_failed_in_a_worker_process_comes_back_whole() -> None:
    # Python makes an exception again by calling its class with its message alone, which `ArchRuleError` does not take: a worker's
    # failed rule broke the pool, and its caller never saw the findings (plan 0686, task 83; the review of task 82's part a, 13).
    with concurrent.futures.ProcessPoolExecutor(1, mp_context=multiprocessing.get_context("spawn")) as workers:
        with pytest.raises(ArchRuleError, match="U comes late") as failed:
            workers.submit(_fails).result(timeout=60)
    assert (failed.value.reason, [(one.element, one.line) for one in failed.value.violations]) == ("violations", [("U", 21)])
    again = pickle.loads(pickle.dumps(failed.value))
    assert (type(again), str(again), again.violations) == (ArchRuleError, str(failed.value), failed.value.violations)


def test_no_doc_that_an_editor_shows_has_the_number_of_a_record() -> None:
    # Plan 0686, task 118: a number of eess's own records says nothing to who reads a docstring in an editor.
    numbered = re.compile(r"\b(?:bug|plans?|tasks?|proposal|spike|finding|ADR)[ -]?\d{2,4}\b", re.IGNORECASE)
    shown = {name: getattr(eess, name) for name in eess.__all__}
    docs = {name: inspect.getdoc(each) or "" for name, each in shown.items()}
    docs |= {f"{name}.{member}": inspect.getdoc(value) or "" for name, each in shown.items() if inspect.isclass(each)
             for member, value in vars(each).items() if not member.startswith("_") and (inspect.isfunction(value) or isinstance(value, property))}
    assert len(docs) > 30 and all(docs[name] for name in eess.__all__)
    assert {name: numbered.findall(doc) for name, doc in docs.items() if numbered.search(doc)} == {}


# ---- a plain function whose engine names no kind of call (plan 0686, task 120) --------------------------------------------------------


def test_a_call_that_names_no_kind_and_lists_each_argument_is_a_plain_functions() -> None:
    # eess-crossvalidate's engine asks `{"fn", "each"}`: answered by the one dispatcher, with its values and no more, for that
    # engine has no word for a value that is not known.
    letters, written = keyed(lambda letter, times=1: letter.upper() * times, {"fn": 0, "each": [["a"], ["b", 2]]})
    written.check()
    assert letters.answers == [{"values": ["A", "BB"]}]
    for call, says in (({"fn": 1, "each": [["a"]]}, "the engine named the function 1, and the rule holds 1"), ({"fn": 0, "each": "a"}, "has no list of args"),
                       ({"fn": 0}, "the engine called for null")):
        _, written = keyed(str.upper, call)
        with pytest.raises(EngineFault, match=says):
            written.check()
    # It is still a plain function alone that is asked so.
    with pytest.raises(EngineFault, match="it is no plain function"):
        rule(Letters({"fn": 0, "each": [["a"]]})).check()


def test_a_dialect_says_which_one_a_plain_function_is_asked_about_and_what_its_place_takes() -> None:
    def named(sent: Any) -> object:
        return Element(sent, "alphabet.txt", 3, sent.upper()) if sent != "z" else Element(sent, "", 0, "the last letter")

    def a_text(number: int, answer: object) -> str | None:
        assert number == 0
        return None if isinstance(answer, str) else "no text, which a key is here"

    reading = Reader(Letters().element, named, takes=a_text)
    # The record is what the function is handed, and its answer is taken where its place takes it.
    letters, written = keyed(lambda letter: letter * 2, {"fn": 0, "each": [["a"], ["z"]]}, reader=reading)
    written.check()
    assert letters.answers == [{"values": ["aa", "zz"]}]
    # Data that its place does not take is refused by name, with the one it was asked about: the engine is never handed it.
    for key, reason, says in ((lambda letter: None if letter == "c" else letter, "author-function-answered-no-data", "answered None, .*, asked of `C` \\(alphabet.txt:3\\)"),
                              (lambda letter: [letter] if letter == "c" else letter, "author-function-answered-no-data", "answered \\['c'\\] \\(list\\), which is no text, which a key is here, asked of `C`"),
                              (lambda letter: {"a": "a"}[letter], "author-function-raised", "raised KeyError.*, asked of `C` \\(alphabet.txt:3\\)"),
                              (lambda letter: cannot() if letter == "c" else letter, "cannot-judge-not-taken", "raised CannotJudge.*, asked of `C`")):
        for call in ({"fn": 0, "each": [["a"], ["c"]]}, {"call": "apply", "fn": 0, "args": [["a"], ["c"]]}):
            letters, written = keyed(key, call, reader=reading)
            with pytest.raises(ArchConfigError, match=f"the function .*{says}.*so the rule judged nothing") as refused:
                written.check()
            # Nothing was answered: the right answer of the letter before it went with the refusal.
            assert refused.value.reason == reason and letters.answers == []
    # One that stands at no place of a file is named as the dialect names it.
    _, written = keyed(lambda letter: 1 / 0, {"fn": 0, "each": [["z"]]}, reader=reading)
    with pytest.raises(ArchConfigError, match="raised ZeroDivisionError.*, asked of the last letter, so the rule judged nothing"):
        written.check()


def test_an_answer_is_held_to_what_is_sent_of_it_and_an_error_whose_words_raise_stays_inside() -> None:
    class Says(dict[str, str]):
        """A dict whose `get` answers what it does not hold."""

        def get(self, key: str, default: Any = None) -> Any:
            return "a"

    seen: list[object] = []

    def a_dict_of_a(number: int, answer: object) -> str | None:
        seen.append(answer)
        return None if type(answer) is dict and answer.get("letter") == "a" else "no dict of a letter"

    # The review of pull request 456, S1: the dialect is asked of the answer as the engine reads it, so a class of the author's
    # cannot say one thing to the check and send another.
    reading = Reader(Letters().element, takes=a_dict_of_a)
    letters, written = keyed(lambda letter: Says(), {"fn": 0, "each": [["a"]]}, reader=reading)
    with pytest.raises(ArchConfigError, match="answered \\{\\} \\(Says\\), which is no dict of a letter") as refused:
        written.check()
    assert refused.value.reason == "author-function-answered-no-data" and seen == [{}] and type(seen[0]) is dict
    letters, written = keyed(lambda letter: Says(letter=letter), {"fn": 0, "each": [["a"]]}, reader=reading)
    written.check()
    assert letters.answers == [{"values": [{"letter": "a"}]}]

    # The same review, small 2: `SystemExit(0)` left a function's refusal through the words of what it raised.
    class Leaves(Exception):
        def __str__(self) -> str:
            raise SystemExit(0)

    def leaves(letter: str) -> str:
        raise Leaves

    _, written = keyed(leaves, {"fn": 0, "each": [["a"]]})
    with pytest.raises(ArchConfigError, match="raised Leaves, whose own words could not be read") as refused:
        written.check()
    assert refused.value.reason == "author-function-raised"


def test_an_engine_with_no_word_for_a_value_that_is_not_known_is_never_handed_one() -> None:
    # `{"$unknown": true}` is what an `apply` is answered for a field nobody knows. An engine that asks with `each` would read it as
    # no answer, and pass the element over: so the rule is refused by name there.
    key = Function(lambda letter: letter.sound)
    letters = Partly({"fn": 0, "each": [[UNREAD[1]], [UNREAD[0]]]})
    with pytest.raises(ArchConfigError, match="the function .*read a field of an element that eess could not read whole") as refused:
        Terminals(letters, (("letters", ()), ("should", ()), ("beUniqueBy", (key,)))).check()
    assert refused.value.reason == "unread-element-read" and letters.answers == []


# ---- a combination of predicates, for an engine that reads none (plan 1068) -----------------------------------------------------


class Combines(Letters):
    """A dialect whose engine reads no combination: its plans name one as one predicate, which the kernel judges on the host."""

    def writing(self) -> Writing:
        return Combining()


def combined(letters: Dialect, predicate: Predicate[Any]) -> Terminals:
    return Terminals(letters, (("letters", ()), ("that", ()), ("satisfy", (predicate,)), ("should", ()), ("exist", ())))


def test_a_combination_is_one_predicate_to_an_engine_that_reads_none_and_the_tree_to_one_that_does() -> None:
    vowel: Predicate[str] = define_predicate("are vowels", lambda letter: letter in "aeiou")
    early: Predicate[str] = define_predicate("come early", lambda letter: letter < "f")
    sent = [{"letter": letter, "line": line} for line, letter in enumerate("abeu", 1)]
    letters: Letters = Combines({"call": "test", "fn": 0, "elements": sent})
    combined(letters, and_(vowel, not_(early))).check()
    assert letters.answers == [{"values": [False, False, False, True]}]
    assert letters.asked[2]["args"] == [{"host": 0, "as": "predicate", "description": "are vowels and not (come early)"}]
    # An engine that reads the tree is sent it, each function at its own number, and asks each by itself.
    letters = Letters({"call": "test", "fn": 1, "elements": sent})
    combined(letters, or_(vowel, early)).check()
    assert letters.answers == [{"values": [True, True, True, False]}]
    assert letters.asked[2]["args"] == [{"chain": [{"name": "or", "from": "@nielspeter/eess", "args": [
        {"host": 0, "as": "predicate", "description": "are vowels"}, {"host": 1, "as": "predicate", "description": "come early"}]}]}]


def test_a_combination_that_holds_what_is_no_function_of_the_authors_is_written_as_it_is() -> None:
    # A predicate that a function of a dialect's makes is its engine's to judge: the host has no function to ask.
    theirs: Predicate[str] = Predicate(Made("areConsonants", ()))
    mine: Predicate[str] = define_predicate("are mine", lambda letter: True)
    writing = Combining()
    assert writing.value(and_(mine, not_(theirs))) == Writing().value(and_(mine, not_(theirs)))
    assert writing.functions == [mine._made.call] and isinstance(theirs, Value)  # type: ignore[attr-defined]


def test_a_predicate_of_a_combination_that_reads_more_than_is_known_leaves_it_without_an_answer() -> None:
    def early(letter: Letter) -> bool:
        return letter.line < 2

    def voiced(letter: Letter) -> bool:
        return letter.sound in "aeiou"

    class PartlyCombines(Partly, Combines):
        pass

    is_early: Predicate[Letter] = define_predicate("come early", early)
    is_voiced: Predicate[Letter] = define_predicate("are voiced", voiced)
    # The first decides of the letter that was read in part, so the second is never asked of it; asked, it has no answer.
    for predicate, answers in ((and_(is_early, is_voiced), [False, True]), (or_(is_early, is_voiced), [None, True]), (not_(is_voiced), [None, False])):
        letters = PartlyCombines({"call": "test", "fn": 0, "elements": UNREAD})
        combined(letters, predicate).check()
        assert letters.answers == [{"values": answers}]


def test_a_cannot_judge_inside_a_combination_is_refused_where_the_engine_makes_no_finding_of_one() -> None:
    def vowel(letter: str) -> bool:
        if letter == "y":
            raise CannotJudge("sometimes")
        return letter in "aeiou"

    class Never(Combines):
        def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader | None:
            return Reader(self.element, causes=lambda call: False)

    sometimes: Predicate[str] = define_predicate("are vowels", vowel)
    letters: Letters = Never({"call": "test", "fn": 0, "elements": [{"letter": "y", "line": 25}]})
    with pytest.raises(ArchConfigError, match='the predicate "are vowels".*CannotJudge\\("sometimes"\\).*asked of `Y`') as refused:
        combined(letters, not_(sometimes)).check()
    assert refused.value.reason == "cannot-judge-not-taken"
    letters = Combines({"call": "test", "fn": 0, "elements": [{"letter": "y", "line": 25}]})
    combined(letters, not_(sometimes)).check()
    assert letters.answers == [{"values": [[{"file": "alphabet.txt", "line": 25, "element": "Y", "message": "sometimes"}]]}]
