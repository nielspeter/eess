"""How the engine's question of a function the author of a rule wrote (`satisfy()`; ADR-025 clause 6; plan 0686, task 117) is
answered: one element at a time. It knows no dialect: which record a function is handed is the dialect's to say
(`Dialect.element`).

A function answers `True` or `False`, or raises `CannotJudge`. Nothing else it does is a verdict: what it raises otherwise
(`sys.exit()` and pytest's `skip()` among it), and an answer that is neither, refuse the rule by name, with the function, the
element and what was raised or answered. Standard library only."""

from __future__ import annotations

import functools
import inspect
import json
import os
import reprlib
from collections.abc import Callable, Mapping, Sequence
from contextvars import ContextVar
from typing import Any, NamedTuple, final

from eess._refusals import ArchConfigError, EngineFault, refusing, said_of

__all__ = ["Answering", "Asked", "CannotJudge", "Element", "called"]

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
    """A function of the author's in one rule, and what it is there, for a report: `the predicate "take a flag"`."""

    function: Callable[..., object]
    role: str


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


class Answering:
    """One rule's functions, as the engine calls them (`eess_binding.Engine.judge_with`): each call's text in, its answer's text out.
    What refuses the rule is raised, and the binding raises it to the terminal as it is. `subject` names the rule, and is asked only then."""

    def __init__(self, functions: Sequence[Asked], element: Callable[[Mapping[str, Any]], Element], subject: Callable[[], str]) -> None:
        self._functions = functions
        self._element = element
        self._subject = subject

    def __call__(self, text: str) -> str:
        call = json.loads(text)
        if call.get("call") != "test":
            raise EngineFault("host-call-not-known", f"the engine called for {json.dumps(call.get('call'))}, which this version of eess does not answer")
        asked = self._functions[call["fn"]]
        return json.dumps({"values": [self._said(asked, self._element(sent)) for sent in call["elements"]]})

    def _said(self, asked: Asked, element: Element) -> bool | list[dict[str, Any]]:
        """What the function says of one element: its answer, or why it cannot judge it."""
        made: list[CannotJudge] = []
        token = _MADE.set(made)
        try:
            answer: object = asked.function(element.record)
        except KeyboardInterrupt:
            raise
        except CannotJudge as error:
            return [_cause(element, error)]
        except BaseException as error:  # noqa: BLE001 - whatever it raises, `SystemExit` and a test runner's skip among it, judged nothing
            raise self._refused("author-function-raised", asked, element, f"raised {said_of(error, *_where(asked.function))}") from error
        finally:
            _MADE.reset(token)
        if made:
            return [_cause(element, made[0])]
        if answer is True or answer is False:
            return answer
        raise self._refused("author-function-answered-no-bool", asked, element, f"answered {_shown(answer)}")

    def _refused(self, reason: str, asked: Asked, element: Element, did: str) -> ArchConfigError:
        return ArchConfigError(
            f'{asked.role} ({called(asked.function)}) {did}, asked of `{element.name}` '
            f"({_from_here(element.file)}:{element.line}), so the rule judged nothing. Have it answer True or False of every element, "
            'or raise CannotJudge("why") for one it cannot judge.',
            reason=reason, subject=self._subject())


def _cause(element: Element, error: CannotJudge) -> dict[str, Any]:
    return {"file": element.file, "line": element.line, "element": element.name, "message": str(error)}


def _where(function: object) -> tuple[str, str]:
    """The file a function is written in, as Python holds it and as a report writes it."""
    while isinstance(function, functools.partial):
        function = function.func
    code = getattr(function, "__code__", None) or getattr(getattr(type(function), "__call__", None), "__code__", None)
    return ("", "") if code is None else (code.co_filename, _from_here(code.co_filename))


def _shown(answer: object) -> str:
    """An answer that is none, as its author would recognise it."""
    if inspect.iscoroutine(answer):
        # Closed, or Python writes "was never awaited" beside this, which says nothing of the rule.
        answer.close()
        return "a coroutine, for it is an `async def`, which nothing awaits here: write it as a plain `def`"
    if answer is None:
        return "None, as a function does that ends without a `return`"
    return f"{reprlib.repr(answer)} ({type(answer).__name__}), which is neither True nor False"
