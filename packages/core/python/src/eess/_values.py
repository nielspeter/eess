"""What a rule is given that is more than a text or a number (ADR-027 clause 2; plan 0686, task 82): the predicates and conditions
every dialect takes, the options a step takes by name, the dicts within them, and a function of the author's. Each is kept as
it was given and written into the plan as every host of the family writes it. What an option does not take is refused at the
author's line, with the form to write: in a dict no type checker has read, a key misspelt would be another rule. Standard library
only."""

from __future__ import annotations

import difflib
import inspect
import json
import os
import re
from collections.abc import Callable, Iterable, Mapping, Sequence, Sized
from typing import TYPE_CHECKING, Any, Generic, TypeVar, final

from eess._functions import called
from eess._refusals import ArchConfigError, Finding
from eess._runtime import Function, InPlan, Made, Pattern, Referred, Writing, _value, not_given, raw_pattern

if TYPE_CHECKING:
    from eess._builder import ConditionContext

__all__ = ["FLAG", "NUMBER", "TEXT", "Condition", "Each", "MadeFunction", "OneOf", "Predicate", "Shape", "SilentExclusion", "Takes", "Value",
           "define_condition", "define_predicate", "each", "referred", "there"]

T_contra = TypeVar("T_contra", contravariant=True)


def seen_from(here: str, stood: str, path: str) -> str:
    """`path`, which was written where the process stood in `stood`, as it is written in `here`. A whole one is the same anywhere."""
    return path if os.path.isabs(path) else os.path.relpath(os.path.join(stood, path), here)


class Value(InPlan):
    """A value with a type of its own, which a function of eess's makes: the plan writes the call that made it."""

    #: Where the process stood as its call was made, where that call reads a path from there.
    _stood: str | None = None

    def __init__(self, made: InPlan) -> None:
        self._made = made

    def in_plan(self, writing: Writing) -> dict[str, Any]:
        """The call as its author wrote it, where the process stands where he wrote it; from another folder, each path it reads is
        written from there, so the same files are judged, and a finding's file leads to its own (`madeHere` in TypeScript)."""
        plan = self._made.in_plan(writing)
        if not writing.placed or self._stood is None or self._stood == writing.here:
            return plan
        [call] = plan["chain"]
        return {"chain": [{**call, "args": self._seen_from(writing.here, self._stood, call["args"])}]}

    def _seen_from(self, here: str, stood: str, args: Sequence[Any]) -> list[Any]:
        """The arguments of its call, made in `stood`, as `here` reads them: those of a call that names the folder it reads, `cwd`."""
        cwd = args[0].get("cwd")
        return [{**args[0], "cwd": stood if cwd is None else seen_from(here, stood, cwd)}]

    def __repr__(self) -> str:
        return f"{type(self).__name__}({json.dumps(self.in_plan(Writing()))})"


class Predicate(Value, Generic[T_contra]):
    """A filter a rule is given, `.that().satisfy(…)`: made by a function of the dialect's, by `define_predicate()`, or of others by
    `and_()`, `or_()` and `not_()`."""


class Condition(Value, Generic[T_contra]):
    """A condition a rule is given, `.should().satisfy(…)`: made by a function of the dialect's or by `define_condition()`."""


class SilentExclusion(Value):
    """An exclusion declared to waive nothing in some runs, with the reason (`silent()`)."""


class _Written(InPlan):
    """A predicate or a condition the author wrote: the plan names its function, and says what it is and how it describes itself."""

    def __init__(self, kind: str, description: str, call: Callable[..., object], message: str | None = None) -> None:
        self.kind, self.description, self.call, self.message = kind, description, call, message

    @property
    def role(self) -> str:
        """What a report says it is."""
        return f'the {self.kind} "{self.description}"'

    def in_plan(self, writing: Writing) -> dict[str, Any]:
        number = writing.function(self.call)
        writing.roles[number] = self.role
        writing.kinds[number] = self.kind
        if self.message is not None:
            writing.each[number] = self.message
        written = {"host": number, "as": self.kind, "description": self.description}
        return written if self.message is None else {**written, "each": self.message}


@final
class Each(Generic[T_contra]):
    """What `each()` makes: a function of one element, and what a finding says of one that it answers `False` for."""

    def __init__(self, test: Callable[[T_contra], bool], message: str) -> None:
        self.test, self.message = test, message

    def __repr__(self) -> str:
        return f"each({called(self.test)}, {self.message!r})"


def each[T](test: Callable[[T], bool], message: str) -> Each[T]:
    """What `define_condition` takes for a condition of one element: `test` is asked of each element the rule selects, and each it
    answers `False` for is a finding that says `message`. It raises `CannotJudge` for one it cannot judge."""
    __tracebackhide__ = True
    if not callable(test) or isinstance(test, InPlan) or not isinstance(message, str):
        raise TypeError("each() takes a function of one element, and then what a finding says of one that it answers `False` for, a text")
    if not message.strip():
        raise ValueError("each() was given no words for its findings to say")
    return Each(test, message)


def define_predicate[T](description: str, test: Callable[[T], bool], /) -> Predicate[T]:
    """A filter of your own, for `.that().satisfy(…)`: `test` is given each element and says whether it is judged. `description`
    says it in the rule's sentence. Annotate the parameter of `test` with the element the rule is about (`MdLink`, `Function`): a
    record of what its file writes, whose fields a type checker knows. It raises `CannotJudge("why")` for one it cannot judge."""
    __tracebackhide__ = True
    return Predicate(_Written("predicate", *_described("define_predicate", description, test)))


def define_condition[T](description: str, evaluate: Each[T] | Callable[[list[T], ConditionContext], list[Finding]], /) -> Condition[T]:
    """A condition of your own, for `.should().satisfy(…)`. One that judges an element by itself is written with `each`, and is
    asked of one at a time: `define_condition("take no flag", each(takes_no_flag, "takes a flag"))`. eess-py takes no other yet.

    One that needs them all at once (two of one name, say) is a function `evaluate`: it is given the elements judged, each a record
    of what its file writes, and what the rule says of itself (`ConditionContext`), and answers a list with a finding for each that
    fails: `Finding(rule=context["rule"], element=…, file=…, line=…, message=…)`."""
    __tracebackhide__ = True
    if isinstance(evaluate, Each):
        described, test = _described("define_condition", description, evaluate.test)
        return Condition(_Written("condition", described, test, evaluate.message))
    return Condition(_Written("condition", *_described("define_condition", description, evaluate)))


def _described(call: str, description: object, function: Callable[..., object]) -> tuple[str, Callable[..., object]]:
    __tracebackhide__ = True
    if not isinstance(description, str) or not callable(function) or isinstance(function, InPlan):
        raise TypeError(f"{call}() takes what it is called in the rule's sentence, a text, and then the function")
    _, write = _made_by(function)
    if write:
        raise TypeError(f"{call}() takes a function that is given what the rule judges, which `{function.__name__}` is not: write {write}")
    return description, function


def _made_by(function: Callable[..., object]) -> tuple[str | None, str | None]:
    """What a function an author gave without calling it makes, `Predicate` or `Condition` by its annotation, and the call to write:
    of `are_live`, or of a function that takes no element. Of one that is given elements, and of a lambda, neither."""
    name = getattr(function, "__name__", "")
    if not name.isidentifier():  # a lambda
        return None, None
    try:
        signature = inspect.signature(function)
    except (NameError, TypeError, ValueError):  # an annotation that is not there when it is run (3.14 and later); no signature
        return None, None
    makes = re.search(r"\b(?:Predicate|Condition)\b", str(signature.return_annotation))
    if not makes and signature.parameters:
        return None, None
    needed = [p for p in signature.parameters.values() if p.default is p.empty]
    return makes and makes[0], f"`{name}({'…' if needed else ''})`"


class MadeFunction(Made):
    """A function that a function of the dialect's makes, such as `longest_of([…])`, for an option that takes one: the plan writes
    the call that made it, and the engine answers it itself."""

    def __call__(self, *args: object) -> Any:
        raise ArchConfigError("this function is one a rule takes, and the engine calls as it judges: it answers nothing in Python",
                              reason="not-called-here", subject=repr(self))


#: What an argument may be, as it is kept, from the name it was given by and what it was given.
Convert = Callable[[str, object], Any]


def referred(where: str, value: object) -> Any:
    """An element of a selection of the author's own, which the plan names and never copies."""
    return Referred(value)


class OneOf:
    """One of the words an argument takes, as Python's author writes it: each with the plan's, where that is another (`"raise"`)."""

    def __init__(self, *words: str, **others: str) -> None:
        self._words = {word: word for word in words} | {word.rstrip("_"): plan for word, plan in others.items()}

    def __call__(self, where: str, value: object) -> Any:
        __tracebackhide__ = True
        return self.read(where, value, self.forms())

    def read(self, where: str, value: object, forms: Sequence[str]) -> str:
        """The plan's word for `value`; where there is none, it is refused with the `forms` the argument takes and the nearest word."""
        __tracebackhide__ = True
        if isinstance(value, str) and value in self._words:
            return self._words[value]
        write = next((word for word, plan in self._words.items() if plan == value), None) or _nearest(value, self._words)
        raise TypeError(_refusal(where, forms, _said(value), json.dumps(write) if write else None))

    def forms(self) -> list[str]:
        return [json.dumps(word) for word in self._words]


class Takes:
    """What an argument may be: each form it takes, and how what is in it is kept. Its type says the same; this holds where no type
    checker reads the rule, for the engine would judge an option of another form as one left out. `filled`: a list or a dict that
    names what the rule asks for, so that one that came out empty asks for nothing, and is refused."""

    def __init__(self, *, text: bool | OneOf = False, number: bool = False, flag: bool = False, listed: Convert | None = None,
                 mapped: Convert | None = None, shape: Shape | None = None, called: bool = False, value: type | tuple[type, ...] = (),
                 filled: bool = False) -> None:
        self._text, self._number, self._flag, self._called, self._filled = text, number, flag, called, filled
        self._listed, self._mapped, self._shape = listed, mapped, shape
        self._value = value if isinstance(value, tuple) else (value,)

    def __call__(self, where: str, value: object) -> Any:
        __tracebackhide__ = True
        if isinstance(value, re.Pattern) and Pattern in self._value:
            return _value(value)  # refused, with the pattern to write
        if isinstance(value, self._value) or (self._called and isinstance(value, MadeFunction)):
            return value
        if isinstance(value, str) and self._text:
            return value if self._text is True else self._text.read(where, value, self._forms())
        if (type(value) is bool and self._flag) or (type(value) is int and self._number):
            return value
        if self._filled and isinstance(value, Sized) and not len(value) and not isinstance(value, (str, bytes)):
            raise TypeError(f"`{where}` is empty, so it asks for nothing: name one at least, and where any will do, `pattern(\".\")`")
        if isinstance(value, Mapping):
            if self._shape is not None:
                return self._shape.read(where, value)
            if self._mapped is not None:
                return {_text_key(where, key): _held(f"{where}[{key!r}]", each, self._mapped) for key, each in value.items()}
        if isinstance(value, Sequence) and not isinstance(value, (str, bytes)) and self._listed is not None:
            return [_held(f"{where}[{at}]", each, self._listed) for at, each in enumerate(value)]
        if callable(value) and self._called and not isinstance(value, InPlan):
            return Function(value)
        given, write = _said(value), None
        # What is nearly it, with what to write (plan 0686, task 118): a path where a text stands, a set or a generator where a list
        # does, and a list where a value does that a function of the dialect's makes of one.
        of_a_list = next((made for made in (getattr(each, "of_a_list", None) for each in self._value) if isinstance(made, str)), None)
        if isinstance(value, os.PathLike) and self._text:
            write = f"`{where}=str(…)`" if where.isidentifier() else "`str(…)` of it"
        elif self._listed is not None and isinstance(value, Iterable) and not isinstance(value, (str, bytes, Mapping)):
            write = f"`{where}=[*…]`"
        elif of_a_list and isinstance(value, (list, tuple, set, frozenset)):
            write = f"`{of_a_list}`"
        elif isinstance(value, str) and self._listed is not None:
            given, write = "one text", f"`{where}=[{json.dumps(value, ensure_ascii=False)}]`"
        elif isinstance(value, str) and Pattern in self._value:
            write = f"`{raw_pattern(value)}`"
        elif callable(value) and (kinds := {Predicate, Condition} & {*self._value}):
            wanted, (makes, write) = kinds.pop().__name__, _made_by(value)
            if makes not in (None, wanted):  # its call would be refused as well
                given, write = f"a function that makes a `{makes}`", None
            else:
                given, write = "a function", write or f'`define_{wanted.lower()}("what it says", …)`'
        raise TypeError(_refusal(where, self._forms(), given, write))

    def _forms(self) -> list[str]:
        return [*(f"{'an' if each.__name__[0] in 'AEIOU' else 'a'} `{each.__name__}`" for each in self._value),
                *(self._text.forms() if isinstance(self._text, OneOf) else ["a text"] if self._text else []),
                *(["a whole number"] if self._number else []), *(["`True` or `False`"] if self._flag else []),
                *(["a list"] if self._listed is not None else []), *(["a dict"] if self._mapped is not None else []),
                *([f"a dict of {_or(self._shape.keys(), 'and')}"] if self._shape else []), *(["a function"] if self._called else [])]


#: The plain values an argument may be.
TEXT, NUMBER, FLAG = Takes(text=True), Takes(number=True), Takes(flag=True)


class Shape:
    """The options a step takes by name, or the keys of a dict within one: each as Python writes it, with the plan's name for it and
    what it takes; and which of them it needs."""

    def __init__(self, fields: Mapping[str, tuple[str, Convert]], needs: Sequence[str] = ()) -> None:
        self._fields, self._needs = fields, needs

    def keys(self) -> list[str]:
        return [f"`{name}`" for name in self._fields]

    def __call__(self, where: str, value: object) -> Any:
        __tracebackhide__ = True
        return Takes(shape=self)(where, value)

    def given(self, **options: object) -> tuple[dict[str, Any], ...]:
        """The options of a step as one argument of its plan, or none where none is given."""
        __tracebackhide__ = True
        for name in self._needs:
            if options[name] is None:
                raise TypeError(f"`{name}` is `None`, and the step needs it")
        given = {name: value for name, value in options.items() if not not_given(name, value)}
        return (self._kept(given, ""),) if given else ()

    def some(self, step: str, **options: object) -> dict[str, Any]:
        """The options of a step that takes at least one of them."""
        __tracebackhide__ = True
        given = self.given(**options)
        if not given:
            raise TypeError(f"{step}() takes at least one of {', '.join(options)}, by name")
        return given[0]

    def read(self, where: str, value: Mapping[Any, object]) -> dict[str, Any]:
        """A dict the author wrote."""
        __tracebackhide__ = True
        for key, each in value.items():
            if key not in self._fields:
                near = _nearest(key, self._fields)
                raise TypeError(f"`{where}` has no key {key!r}" + (f": write {near!r}" if near else f": it takes {_or(self.keys(), 'and')}"))
            if each is None:
                raise TypeError(f"`{where}[{key!r}]` is `None`, which is no value: leave the key out")
        missing = [name for name in self._needs if name not in value]
        if missing:
            raise TypeError(f"`{where}` needs {_or([repr(name) for name in missing], 'and')}")
        return self._kept(value, f"{where}.")

    def _kept(self, given: Mapping[str, object], at: str) -> dict[str, Any]:
        __tracebackhide__ = True
        return {self._fields[name][0]: self._fields[name][1](f"{at}{name}", value) for name, value in given.items()}


def _text_key(where: str, key: object) -> str:
    __tracebackhide__ = True
    if not isinstance(key, str):
        raise TypeError(f"`{where}` takes a dict of texts, and has the key {key!r}")
    return key


def _held(where: str, value: object, takes: Convert) -> Any:
    __tracebackhide__ = True
    if value is None:
        raise TypeError(f"`{where}` is `None`, which is no value: leave it out")
    return takes(where, value)


def there(takes: Convert, where: str, value: object) -> tuple[Any, ...]:
    """An argument that may be left out, as the plan has it: absent, never null."""
    __tracebackhide__ = True
    return () if not_given(where, value) else (takes(where, value),)


def _refusal(where: str, forms: Sequence[str], given: str, write: str | None) -> str:
    return f"`{where}` takes {_or(forms)}, and was given {given}" + (f": write {write}" if write else "")


def _nearest(value: object, words: Mapping[str, object]) -> str | None:
    return next(iter(difflib.get_close_matches(value, words, 1)), None) if isinstance(value, str) else None


def _or(words: Sequence[str], last: str = "or") -> str:
    return words[0] if len(words) == 1 else f"{', '.join(words[:-1])} {last} {words[-1]}"


def _said(value: object) -> str:
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    return f"`{value!r}`" if value is None or isinstance(value, (bool, int, float)) else type(value).__name__
