"""How the engine's calls of the functions the author of a rule wrote (`satisfy()`, `key=…`; ADR-025 clause 6; plan 0686, tasks 117
and 85) are answered, for every dialect: `test`, a predicate or a condition asked of one element at a time; `evaluate`, a condition
over what a rule selected; `apply`, a plain function of its arguments. It knows no dialect: which record a function is handed, and
whether the engine takes "cannot judge" for an answer where it asks, is the dialect's to say (`Dialect.reader`).

A function answers what its place asks, or raises `CannotJudge`. Nothing else it does is a verdict: what it raises otherwise
(`sys.exit()` and pytest's `skip()` among it), an answer of another kind, a call this version does not know, and a "cannot judge"
where the engine has no finding to make of it, refuse the rule by name, with the function, the element and what was raised or
answered. Standard library only."""

from __future__ import annotations

import functools
import inspect
import json
import os
import reprlib
from collections.abc import Callable, Mapping, Sequence
from contextvars import ContextVar
from typing import Any, NamedTuple, final

from eess._refusals import ArchConfigError, EngineFault, Finding, refusing, said_of

__all__ = ["Answering", "Asked", "CannotJudge", "Element", "Reader", "Unread", "called"]

__tracebackhide__ = refusing

#: The `CannotJudge`s made while a function is asked of one element, whoever caught them.
_MADE: ContextVar[list[CannotJudge] | None] = ContextVar("eess_cannot_judge", default=None)


@final
class CannotJudge(BaseException):
    """Raised by a function of yours that cannot judge the element it was handed: `raise CannotJudge("its default is computed")`. The
    rule then fails with your words at that element, and nothing waives it, for what was not judged did not pass.

    It is no `Exception`, so a helper's `except Exception:` lets it through. One that is caught all the same, by a bare `except:`,
    counts as if it were not: what the function answers after it is not taken."""

    def __init__(self, why: str) -> None:
        if not isinstance(why, str) or not why.strip():
            raise ValueError("CannotJudge(why) says in words why a function cannot judge its element, and was given none")
        super().__init__(why)
        made = _MADE.get()
        if made is not None:
            made.append(self)


class Asked(NamedTuple):
    """A function of the author's in one rule, and what it is there, for a report: `the predicate "take a flag"`. `kind` is what the
    plan says it is (`predicate`, `condition`, `function`), and `each` what a finding says of an element that a condition of one
    element answers `False` for (`each()`); none of a condition over the whole selection."""

    function: Callable[..., object]
    role: str
    kind: str = "predicate"
    each: str | None = None


def called(function: object) -> str:
    """What an author calls a function: by its name, a method's with its class, the one inside a `functools.partial`, a lambda by the
    line it is on, and any other object by its class."""
    if isinstance(function, functools.partial):
        return f"{called(function.func)} in a `functools.partial`"
    if not callable(function):
        return type(function).__name__
    name = getattr(function, "__qualname__", None)
    if not isinstance(name, str):
        return f"an object of the class `{type(function).__qualname__}`"
    name = name.rpartition("<locals>.")[2]
    if name == "<lambda>":
        code = getattr(function, "__code__", None)
        return f"the lambda at {_from_here(code.co_filename)}:{code.co_firstlineno}" if code is not None else "a lambda"
    return f"`{name}`"


def _from_here(file: str) -> str:
    """A path as a report writes one: from the folder the rules run in, where it is inside it."""
    try:
        path = os.path.relpath(file)
    except ValueError:  # another drive's
        return file
    return file if path.startswith("..") else path.replace(os.sep, "/")


class Element(NamedTuple):
    """One element a function is asked about: the record it is handed, and where and by what name a finding tells of it."""

    record: object
    file: str
    line: int
    name: str


class Unread(Exception):
    """Raised by a dialect's reader for an element its engine could not read whole, and sends as far as it is known: no record is
    made of it, and a predicate is not asked. The engine is answered that nothing was said of it, and reports it as its own."""


def _as_sent(sent: object) -> object:
    return sent


def _always(call: Mapping[str, Any]) -> bool:
    return True


class Reader(NamedTuple):
    """How one dialect reads what its engine sends with a call, for one rule: `element`, an element a function is asked about;
    `argument`, one argument of a plain function, which may be an element or plain data; `causes`, whether the engine makes a
    finding of a "cannot judge" answered to this `test` (where it does not, the rule is refused by name instead)."""

    element: Callable[[Any], Element]
    argument: Callable[[Any], object] = _as_sent
    causes: Callable[[Mapping[str, Any]], bool] = _always


#: What `ConditionContext` calls each member of the context an engine sends.
_CONTEXT = {"rule": "rule", "because": "because", "ruleId": "rule_id", "suggestion": "suggestion", "docs": "docs",
            "identifyByArgument": "identify_by_argument"}
#: What a finding of the author's is sent as, in this order, each where it has one.
_FINDING = (("rule", "rule"), ("element", "element"), ("file", "file"), ("line", "line"), ("message", "message"), ("rule_id", "ruleId"),
            ("because", "because"), ("suggestion", "suggestion"), ("docs", "docs"))
_ONE = 'Have it answer True or False of every element, or raise CannotJudge("why") for one it cannot judge.'


class Answering:
    """One rule's functions, as the engine calls them (`eess_binding.Engine.judge_with`): each call's text in, its answer's text out.
    What refuses the rule is raised, and the binding raises it to the terminal as it is. `subject` names the rule, and is asked only then."""

    def __init__(self, functions: Sequence[Asked], reader: Reader | Callable[[Mapping[str, Any]], Element], subject: Callable[[], str]) -> None:
        self._functions = functions
        self._reader = reader if isinstance(reader, Reader) else Reader(reader)
        self._subject = subject

    def __call__(self, text: str) -> str:
        call = json.loads(text)
        answer = {"test": self._test, "evaluate": self._evaluate, "apply": self._apply}.get(call.get("call"))
        if answer is None:
            raise EngineFault("host-call-not-known", f"the engine called for {json.dumps(call.get('call'))}, which this version of eess does not answer")
        number = call.get("fn")
        if type(number) is not int or not 0 <= number < len(self._functions):
            raise EngineFault("host-call-not-known", f"the engine named the function {json.dumps(number)}, and the rule holds {len(self._functions)}")
        return json.dumps(answer(self._functions[number], call), allow_nan=False)

    def _test(self, asked: Asked, call: Mapping[str, Any]) -> dict[str, Any]:
        """A predicate, or a condition of one element, asked of each element: its answer, or why it cannot judge it."""
        if asked.kind == "function" or (asked.kind == "condition" and asked.each is None):
            raise EngineFault("host-call-not-known", f"the engine asked {asked.role} of one element at a time, which it is not written for")
        causes = self._reader.causes(call)
        return {"values": [self._asked(asked, sent, causes) for sent in _listed(call, "elements")]}

    def _asked(self, asked: Asked, sent: object, causes: bool) -> bool | list[dict[str, Any]] | None:
        try:
            element = self._reader.element(sent)
        except Unread:
            return None
        return self._said(asked, element, causes)

    def _evaluate(self, asked: Asked, call: Mapping[str, Any]) -> dict[str, Any]:
        """A condition over what the rule selected: a finding for each element that fails it."""
        if asked.kind != "condition":
            raise EngineFault("host-call-not-known", f"the engine asked {asked.role} for findings, and it is no condition")
        elements = [self._reader.element(sent) for sent in _listed(call, "elements")]
        sent = call.get("context")
        context = {_CONTEXT[key]: value for key, value in sent.items() if key in _CONTEXT} if isinstance(sent, Mapping) else {}
        if asked.each is not None:
            # One element at a time: a finding where it answers `False`, in the words `each()` was given.
            found = [{"rule": context.get("rule", ""), "element": element.name, "file": element.file, "line": element.line, "message": asked.each}
                     for element in elements if self._said(asked, element, False) is False]
        else:
            answer = self._called(asked, None, lambda: asked.function([element.record for element in elements], context), False)
            if not isinstance(answer, (list, tuple)) or not all(isinstance(one, Finding) for one in answer):
                raise self._refused("author-function-answered-no-findings", asked, None, f"answered {_shown(answer, 'no list of findings')}",
                                    "Have it answer a list, of a `Finding(rule=context[\"rule\"], element=…, file=…, line=…, message=…)` for each "
                                    "element that fails and of nothing where none does.")
            found = [{key: getattr(one, name) for name, key in _FINDING if getattr(one, name) is not None} for one in answer]
            for one in found:
                if not all(isinstance(one.get(key), str) for key in ("rule", "element", "file", "message")) or type(one.get("line")) is not int:
                    raise self._refused("author-function-answered-no-findings", asked, None, f"answered a finding that says no text or no line where one stands, {reprlib.repr(one)}",
                                        "Give each `Finding` its `rule`, `element`, `file` and `message` as texts, and its `line` as a whole number.")
        return {"violations": found, "keys": [list(one) for one in found]}

    def _apply(self, asked: Asked, call: Mapping[str, Any]) -> dict[str, Any]:
        """A plain function of its arguments (`key=…`), once for each list of them: what it answered each time, which is data."""
        if asked.kind != "function":
            raise EngineFault("host-call-not-known", f"the engine called {asked.role} with arguments, and it is no plain function")
        values = []
        for args in _listed(call, "args"):
            given = [self._reader.argument(sent) for sent in args]
            answer = self._called(asked, None, lambda given=given: asked.function(*given), False)  # type: ignore[misc]
            if not _is_data(answer):
                raise self._refused("author-function-answered-no-data", asked, None, f"answered {_shown(answer, 'no data that a rule takes there')}",
                                    "Have it answer what its place in the rule takes: a text, True or False, None, or a list or a dict of those.")
            values.append(answer)
        return {"values": values, "tagged": True}

    def _said(self, asked: Asked, element: Element, causes: bool) -> bool | list[dict[str, Any]]:
        """What the function says of one element: its answer, or why it cannot judge it."""
        answer = self._called(asked, element, lambda: asked.function(element.record), causes)
        if isinstance(answer, CannotJudge):
            return [_cause(element, answer)]
        if answer is True or answer is False:
            return answer
        raise self._refused("author-function-answered-no-bool", asked, element, f"answered {_shown(answer)}", _ONE)

    def _called(self, asked: Asked, element: Element | None, call: Callable[[], object], causes: bool) -> object:
        """What a function answered; the `CannotJudge` it raised or made, where the engine takes one (`causes`). Whatever else it
        raised refuses the rule, and so does a "cannot judge" that the engine has no finding for."""
        made: list[CannotJudge] = []
        token = _MADE.set(made)
        try:
            answer = call()
        except KeyboardInterrupt:
            raise
        except CannotJudge as error:
            made.insert(0, error)
            answer = None
        except BaseException as error:  # noqa: BLE001 - whatever it raises, `SystemExit` and a test runner's skip among it, judged nothing
            raise self._refused("author-function-raised", asked, element, f"raised {said_of(error, *_where(asked.function))}", _ONE) from error
        finally:
            _MADE.reset(token)
        if not made:
            return answer
        if causes:
            return made[0]
        raise self._refused("cannot-judge-not-taken", asked, element, f'raised CannotJudge("{made[0]}"), and where it is asked here the engine has no finding to make of that',
                            "Here every element is answered True or False: have the function judge each, or leave what it cannot judge out with a filter of eess's own before it.")

    def _refused(self, reason: str, asked: Asked, element: Element | None, did: str, remedy: str) -> ArchConfigError:
        of = "" if element is None else f", asked of `{element.name}` ({_from_here(element.file)}:{element.line})"
        return ArchConfigError(f"{asked.role} ({called(asked.function)}) {did}{of}, so the rule judged nothing. {remedy}", reason=reason, subject=self._subject())


def _listed(call: Mapping[str, Any], member: str) -> list[Any]:
    held = call.get(member)
    if not isinstance(held, list):
        raise EngineFault("host-call-not-known", f"the engine's call {json.dumps(call.get('call'))} has no list of {member}")
    return held


def _is_data(answer: object) -> bool:
    """Whether an answer is what a plain function of a rule answers: a text, a flag, none, or a list or a dict of those."""
    if answer is None or isinstance(answer, (str, bool)):
        return True
    if isinstance(answer, (list, tuple)):
        return all(_is_data(one) for one in answer)
    return isinstance(answer, Mapping) and all(isinstance(key, str) and (_is_data(one) or type(one) is int) for key, one in answer.items())


def _cause(element: Element, error: CannotJudge) -> dict[str, Any]:
    return {"file": element.file, "line": element.line, "element": element.name, "message": str(error)}


def _where(function: object) -> tuple[str, str]:
    """The file a function is written in, as Python holds it and as a report writes it."""
    while isinstance(function, functools.partial):
        function = function.func
    code = getattr(function, "__code__", None) or getattr(getattr(type(function), "__call__", None), "__code__", None)
    return ("", "") if code is None else (code.co_filename, _from_here(code.co_filename))


def _shown(answer: object, lacking: str = "neither True nor False") -> str:
    """An answer that is none, as its author would recognise it; `lacking`: what it is not."""
    if inspect.iscoroutine(answer):
        # Closed, or Python writes "was never awaited" beside this, which says nothing of the rule.
        answer.close()
        return "a coroutine, for it is an `async def`, which nothing awaits here: write it as a plain `def`"
    if answer is None:
        return "None, as a function does that ends without a `return`"
    return f"{reprlib.repr(answer)} ({type(answer).__name__}), which is {lacking}"
