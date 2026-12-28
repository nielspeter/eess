"""The kernel's own rule in Python, `correspondence()` (ADR-027 clause 4 as amended; plan 1075), written by hand once: the hook
its generated builder stands on. The kernel judges it (`{"op": "rule"}`): the matching, what was examined and the findings are its
own, and each function of the author's is asked back, by the runtime's one dispatcher (`eess._functions.Answering`), as a plain
function of what it is handed. This says only which function a call of the kernel's means, what that function is handed, and what
its place takes: the kernel reads an answer of another kind as a refusal of its own, in words no author wrote, so each is held
here first, by the function's name. The rule's steps go to the kernel as they were written, which reads its reason, its id and
what it excludes from them: nothing of a rule is worked out here. Standard library and `eess_binding` only."""

from __future__ import annotations

import reprlib
from collections.abc import Callable, Mapping, Sequence
from typing import Any, NamedTuple

import eess_binding

from eess._functions import Element, Reader
from eess._refusals import EngineFault, refusing
from eess._runtime import HOST, Dialect, Writing

__all__ = ["HOOK"]

__tracebackhide__ = refusing

#: An element as a refusal shows it: enough of it to tell which one it is.
_SHOWN = reprlib.Repr()
_SHOWN.maxother = _SHOWN.maxstring = 120

#: What asks a function of some lists of arguments, and answers what it said of each (`Answering.applied`).
Applied = Callable[[int, Sequence[Sequence[object]]], list[Any]]


def _info(answer: object) -> str | None:
    """What `identify` answers of an element: how a finding names it."""
    told = 'no dict of a `"name"`, a text, and, where it has them, its `"file"`, a text, and its `"line"`, a whole number, and nothing else'
    if type(answer) is not dict or type(answer.get("name")) is not str or not answer.keys() <= {"name", "file", "line"}:
        return told
    return told if type(answer.get("file", "")) is not str or type(answer.get("line", 0)) is not int else None


def _text(answer: object) -> str | None:
    return None if type(answer) is str else "no text"


def _flag(answer: object) -> str | None:
    return None if type(answer) is bool else "no answer of `True` or `False`"


def _texts(answer: object) -> str | None:
    return None if isinstance(answer, list) and all(type(one) is str for one in answer) else "no list of texts"


class _Side(NamedTuple):
    """One side of a correspondence, as its author gave it: its elements, what a finding calls them, and the number of the function
    that says how a finding names one."""

    elements: list[object]
    label: str
    identify: int
    source_empty: bool

    def given(self, functions: Sequence[Callable[..., object]]) -> dict[str, Any]:
        """The selection as a function of the author's is handed it (`suggest`)."""
        return {"elements": [*self.elements], "label": self.label, "identify": functions[self.identify],
                **({"source_empty": True} if self.source_empty else {})}


class _Corresponding(Writing):
    """The plan of one correspondence: beside what the plan names, what each function of the author's is in it."""

    def __init__(self) -> None:
        super().__init__(placed=True)
        self.sides: dict[str, _Side] = {}
        #: The number of the function that keys each side, where one was given; of the one that matches a pair; of those that suggest.
        self.keys: dict[str, int] = {}
        self.match: int | None = None
        self.suggests: dict[str, int] = {}
        #: The functions of each check that compares relations, by the check's place among the checks.
        self.relations: dict[int, dict[str, int]] = {}
        #: What each function is to answer, by its number.
        self.places: dict[int, Callable[[object], str | None]] = {}

    def placed_as(self, written: object, role: str, place: Callable[[object], str | None]) -> int:
        """The number of a function the plan names at `written`, which is told what it is there and what it is to answer."""
        number = written.get("host") if isinstance(written, Mapping) else None
        if type(number) is not int or not 0 <= number < len(self.functions):
            raise EngineFault("plan-not-read", f"{role} is written as {reprlib.repr(written)}, which names no function of the rule's")
        self.roles[number] = role
        self.places[number] = place
        return number


def _identity(element: object) -> object:
    """What two elements are one by, as the kernel asks it (`ids`): a text, a number or a flag by what it says, anything else by
    being the very object, as TypeScript's `Map` holds its keys."""
    if isinstance(element, (str, bool)) or element is None:
        return (type(element), element)
    return ("number", element) if isinstance(element, (int, float)) else id(element)


class Kernel(Dialect):
    """What the kernel gives the runtime of its own rule."""

    package = "@nielspeter/eess"
    host = HOST

    def __init__(self) -> None:
        self._engine: eess_binding.Engine | None = None

    def __reduce__(self) -> str:
        return "HOOK"

    @property
    def engine(self) -> eess_binding.Engine:
        if self._engine is None:
            self._engine = eess_binding.Engine()
        return self._engine

    def writing(self) -> Writing:
        return _Corresponding()

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        """The request a correspondence is judged by: its two sides as the kernel names their elements, by their places, and its steps
        after its head as they were written, which the kernel reads. `context` asks for the receipt and the rule as its `terminal`
        takes them."""
        if not isinstance(writing, _Corresponding):
            raise EngineFault("plan-not-read", "a correspondence whose plan another dialect wrote")
        try:
            head, *steps = plan["chain"]
            [options] = head["args"]
            self._read(options, steps, writing)
        except (KeyError, IndexError, TypeError, ValueError, AttributeError) as lacking:
            raise EngineFault("plan-not-read", f"the correspondence's own plan could not be read: {lacking!r}") from None
        ids: dict[object, int] = {}
        sides = {name: {"label": side.label, "ids": [ids.setdefault(_identity(one), len(ids)) for one in side.elements], "sourceEmpty": side.source_empty}
                 for name, side in writing.sides.items()}
        return {"version": "eess-plan/1", "dialect": "eess", "op": "rule", "cwd": writing.here, "context": True, "host": self.host,
                "plan": {"kind": "correspondence", "class": "CorrespondenceBuilder", "hooks": [], **sides,
                         "matchBy": writing.match is not None,
                         "suggest": {name: name in writing.suggests for name in ("left", "right")},
                         "steps": steps}}

    @staticmethod
    def _read(options: Mapping[str, Any], steps: Sequence[Mapping[str, Any]], writing: _Corresponding) -> None:
        """What the plan's head and its checks say each function of the author's is."""
        for name in ("left", "right"):
            given = options[name]
            elements = [writing.values[one["$host"]] for one in given["elements"]]
            identify = writing.placed_as(given["identify"], f"the function given as `identify` of the {name} side", _info)
            writing.sides[name] = _Side(elements, str(given["label"]), identify, given.get("sourceEmpty") is True)
        key = options.get("keyBy")
        if isinstance(key, Mapping) and "host" not in key:
            writing.keys = {name: writing.placed_as(key[name], f"the function given as `key_by` of the {name} side", _text) for name in ("left", "right")}
        elif key is not None:
            writing.keys = dict.fromkeys(("left", "right"), writing.placed_as(key, "the function given as `key_by`", _text))
        if "matchBy" in options:
            writing.match = writing.placed_as(options["matchBy"], "the function given as `match_by`", _flag)
        writing.suggests = {name: writing.placed_as(given, f"the function given as `suggest` of the {name} side", _text)
                            for name, given in options.get("suggest", {}).items()}
        checks = [step for step in steps if step["name"] in ("beComplete", "preserveRelations")]
        for at, check in enumerate(checks):
            if check["name"] == "preserveRelations":
                [spec] = check["args"]
                writing.relations[at] = {name: writing.placed_as(spec[name], f"the function given as `{name}` of `preserve_relations()`", _texts)
                                         for name in ("left", "right")}

    def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader | None:
        """How the kernel's calls are answered: each names what it asks, a side and its elements by their places, and is asked of
        the function that is that in this rule (`_asks`); each answer is held to its place."""
        if not isinstance(writing, _Corresponding):
            return None
        places = writing.places

        def takes(number: int, answer: object) -> str | None:
            place = places.get(number)
            if place is None:
                raise EngineFault("host-call-not-known", f"the kernel called the function {number}, and the rule does not say what it is")
            return place(answer)

        return Reader(_no_element, takes=takes, asks=lambda call, applied: _asks(writing, call, applied))

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        """What a correspondence with no id is called, as TypeScript's `describeRule()` calls it."""
        return "unnamed"


def _no_element(sent: Any) -> Element:
    raise EngineFault("host-call-not-known", "the kernel asked a function of one element at a time, and a correspondence's are plain functions")


def _asks(writing: _Corresponding, call: Mapping[str, Any], applied: Applied) -> dict[str, Any]:
    """The answer to one call of the kernel's (`eess-kernel-host-call`): the function it means, asked of what it names."""
    asked = call.get("call")

    def side(name: object) -> tuple[str, _Side]:
        if name not in ("left", "right"):
            raise EngineFault("host-call-not-known", f"the kernel's call {asked!r} names the side {name!r}")
        return str(name), writing.sides[str(name)]

    def of(name: str, places: object) -> list[Element]:
        """The elements of a side that a call names by their places, each as a refusal tells of it."""
        held = writing.sides[name].elements
        if not isinstance(places, list) or not all(type(at) is int and 0 <= at < len(held) for at in places):
            raise EngineFault("element-not-read", f"the kernel named the elements {places!r} of the {name} side, which holds {len(held)}")
        return [Element(held[at], "", 0, f"{_SHOWN.repr(held[at])}, of the {name} side") for at in places]

    def identified(name: str, places: object) -> list[Any]:
        return applied(writing.sides[name].identify, [[one] for one in of(name, places)])

    if asked == "identify":
        name, _ = side(call.get("side"))
        return {"values": identified(name, call.get("elements"))}
    if asked == "key":
        name, _ = side(call.get("side"))
        if name not in writing.keys:
            # No key was given: the name `identify` answers is the key.
            return {"values": [one["name"] for one in identified(name, call.get("elements"))]}
        return {"values": applied(writing.keys[name], [[one] for one in of(name, call.get("elements"))])}
    if asked == "match" and writing.match is not None:
        pairs = call.get("pairs")
        if not isinstance(pairs, list) or not all(isinstance(pair, list) and len(pair) == 2 for pair in pairs):
            raise EngineFault("host-call-not-known", f"the kernel asked whether {pairs!r} match, which are no pairs")
        return {"values": applied(writing.match, [[*of("left", [left]), *of("right", [right])] for left, right in pairs])}
    if asked == "suggest":
        name, _ = side(call.get("side"))
        other = writing.sides["right" if name == "left" else "left"]
        if name not in writing.suggests:
            raise EngineFault("host-call-not-known", f"the kernel asked what the {name} side suggests, and the rule has no such function")
        [about] = of(name, [call.get("element")])
        [info] = applied(writing.sides[name].identify, [[about]])
        [value] = applied(writing.suggests[name], [[Element(info, "", 0, about.name), other.given(writing.functions)]])
        return {"value": value}
    if asked == "relations":
        name, _ = side(call.get("side"))
        spec = writing.relations.get(call.get("fn", -1))
        if spec is None:
            raise EngineFault("host-call-not-known", f"the kernel named the check {call.get('fn')!r}, which compares no relations")
        return {"values": applied(spec[name], [[one] for one in of(name, call.get("elements"))])}
    raise EngineFault("host-call-not-known", f"the kernel called for {asked!r}, which a correspondence does not answer")


#: The one hook of the kernel's own rule.
HOOK = Kernel()
