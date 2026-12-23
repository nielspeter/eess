"""What the author of a rule writes by hand in Python (`satisfy()`; ADR-025 clause 6; plan 0686, task 58): a predicate or a
condition over one element at a time, and how the engine's question of it is answered. It knows no dialect: which record a function
is handed is the dialect's to say (`Dialect.element`).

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
from typing import Any, ClassVar, NamedTuple, final

from eess._refusals import ArchConfigError, EngineFault, refusing, said_of

__all__ = ["Answering", "CannotJudge", "Condition", "Each", "Element", "Predicate", "Written", "define_condition", "define_predicate",
           "each", "written"]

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
        _words("CannotJudge(why)", why)
        super().__init__(why)
        made = _MADE.get()
        if made is not None:
            made.append(self)


class Written:
    """A predicate or a condition as a rule holds it. In a plan it is its number among the rule's own (`steps_of`), what it is and its
    author's words for it; the function stays here."""

    kind: ClassVar[str]
    description: str

    def __init__(self, description: str) -> None:
        self.description = description

    @property
    def function(self) -> Callable[[Any], bool]:
        """The author's function."""
        raise NotImplementedError

    def in_plan_as(self, number: int) -> dict[str, Any]:
        """It as the plan writes it, `number` its place among the rule's."""
        return {"host": number, "as": self.kind, "description": self.description}

    def __repr__(self) -> str:
        return f"{type(self).__name__}({self.description!r}, {_called(self.function)})"


@final
class Predicate[E](Written):
    """What `define_predicate` makes: a filter of the author's own, for `satisfy()` after `that()`."""

    kind = "predicate"

    def __init__(self, description: str, test: Callable[[E], bool]) -> None:
        super().__init__(description)
        self.test = test

    @property
    def function(self) -> Callable[[E], bool]:
        return self.test


@final
class Each[E]:
    """What `each` makes: a function of one element, and what a finding says of one that it answers `False` for."""

    def __init__(self, test: Callable[[E], bool], message: str) -> None:
        self.test = test
        self.message = message

    def __repr__(self) -> str:
        return f"each({_called(self.test)}, {self.message!r})"


@final
class Condition[E](Written):
    """What `define_condition` makes: a condition of the author's own, for `satisfy()` after `should()`."""

    kind = "condition"

    def __init__(self, description: str, evaluate: Each[E]) -> None:
        super().__init__(description)
        self.evaluate = evaluate

    @property
    def function(self) -> Callable[[E], bool]:
        return self.evaluate.test

    def in_plan_as(self, number: int) -> dict[str, Any]:
        return {**super().in_plan_as(number), "each": self.evaluate.message}


def define_predicate[E](description: str, test: Callable[[E], bool]) -> Predicate[E]:
    """A filter of your own, for `satisfy()` after `that()`: it keeps the elements `test` answers `True` for, and leaves out those it
    answers `False` for. `description` is what a report calls it, read after "that": `define_predicate("take a flag", takes_a_flag)`.
    `test` is asked of each element that eess-py's own filters keep, wherever `satisfy()` stands among them. It raises
    `CannotJudge` for one it cannot judge."""
    __tracebackhide__ = True
    return Predicate(_words("define_predicate(description, test)", description), _function("define_predicate(description, test)", test))


def define_condition[E](description: str, evaluate: Each[E]) -> Condition[E]:
    """A condition of your own, for `satisfy()` after `should()`: `define_condition("take no flag", each(takes_no_flag, "takes a flag"))`.
    `description` is what a report calls it, read after "should". Each element that `each`'s function answers `False` for is a finding."""
    __tracebackhide__ = True
    _words("define_condition(description, each(test, message))", description)
    if isinstance(evaluate, Each):
        return Condition(description, evaluate)
    if callable(evaluate):
        raise ArchConfigError(
            f"define_condition() was given {_called(evaluate)}, a function of its own. A condition judges one element at a time: write "
            f"`define_condition({json.dumps(description, ensure_ascii=False)}, each(test, \"what a finding says\"))`, with a `test` that "
            "answers True or False of one element. A condition over all the elements at once is not there yet.",
            reason="condition-not-each", subject=description)
    raise TypeError(f"define_condition() takes a description and `each(test, message)`, and was given {type(evaluate).__name__}")


def each[E](test: Callable[[E], bool], message: str) -> Each[E]:
    """What `define_condition` takes: `test` is asked of each element the rule selects, and each it answers `False` for is a finding
    that says `message`. It raises `CannotJudge` for one it cannot judge."""
    __tracebackhide__ = True
    return Each(_function("each(test, message)", test), _words("each(test, message)", message))


def _words(maker: str, given: object) -> str:
    """A text an author gives in words, for a report to repeat; one that says nothing is refused where it is written."""
    __tracebackhide__ = True
    if not isinstance(given, str):
        raise TypeError(f"{maker} takes its words as a text, and was given {type(given).__name__}")
    if not given.strip():
        raise ValueError(f"{maker} was given no words, and a report repeats them")
    return given


def _function[E](maker: str, given: Callable[[E], bool]) -> Callable[[E], bool]:
    __tracebackhide__ = True
    if not callable(given):
        raise TypeError(f"{maker} takes the function itself, and was given {type(given).__name__}")
    return given


def written[W: Written](step: str, kind: type[W], given: W) -> W:
    """What an author gave `step`, which takes a `kind` where it stands; anything else is refused at the author's line, with what to
    write. The plan says a predicate from a condition by what each is, and a kind in the other's place would be read as the other."""
    __tracebackhide__ = True
    if isinstance(given, kind):
        return given
    makes = {Predicate: 'define_predicate("…", test)', Condition: 'define_condition("…", each(test, "…"))'}
    here, made = {Predicate: ("after that()", "a predicate"), Condition: ("after should()", "a condition")}[kind]
    was = "a condition" if isinstance(given, Condition) else "a predicate" if isinstance(given, Predicate) else _called(given)
    raise TypeError(f"{step}() {here} takes {made}, `{makes[kind]}`, and was given {was}")


def _called(function: object) -> str:
    """What an author calls a function: by its name, a method's with its class, the one inside a `functools.partial`, a lambda by the
    line it is on, and any other object by its class."""
    if isinstance(function, functools.partial):
        return f"{_called(function.func)} in a `functools.partial`"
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

    def __init__(self, functions: Sequence[Written], element: Callable[[Mapping[str, Any]], Element], subject: Callable[[], str]) -> None:
        self._functions = functions
        self._element = element
        self._subject = subject

    def __call__(self, text: str) -> str:
        call = json.loads(text)
        if call.get("call") != "test":
            raise EngineFault("host-call-not-known", f"the engine called for {json.dumps(call.get('call'))}, which this version of eess does not answer")
        asked = self._functions[call["fn"]]
        return json.dumps({"values": [self._said(asked, self._element(sent)) for sent in call["elements"]]})

    def _said(self, asked: Written, element: Element) -> bool | list[dict[str, Any]]:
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

    def _refused(self, reason: str, asked: Written, element: Element, did: str) -> ArchConfigError:
        return ArchConfigError(
            f'the {asked.kind} "{asked.description}" ({_called(asked.function)}) {did}, asked of `{element.name}` '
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
