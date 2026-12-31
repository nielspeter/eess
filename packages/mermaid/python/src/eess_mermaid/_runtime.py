"""eess-mermaid's hook into eess's runtime (`eess.internal`, ADR-027 clause 2; plan 0686, task 82), written by hand once: the engine
its rules are asked of, and the class diagram they judge. How a rule is held, written into its plan and judged by its terminals is
the runtime's, one for every dialect. Standard library, `eess` and `eess_binding` only."""

from __future__ import annotations

import os
from collections.abc import Mapping, Sequence
from typing import Any, NoReturn

import eess_binding
from eess import ArchConfigError, EngineFault, Refused
from eess.internal import Asker, Dialect, Element, Made, Reader, Value, Writing, asked, host, refusing, seen_from

from eess_mermaid._steps import SPELLING

__all__ = ["HOOK", "Diagram", "mermaid_parser"]

__tracebackhide__ = refusing


class Diagram(Value):
    """The class diagram a rule judges (`diagram()`)."""

    def __init__(self, made: Made) -> None:
        __tracebackhide__ = True
        super().__init__(made)
        [call] = made.chain()
        given, stood = str(call["args"][0]), os.getcwd()
        said = asked(HOOK.engine.judge, _request("diagram", stood, input=given), "diagram")
        if said.get("ok") is True:
            # One read from a file keeps the folder its path was written in; a diagram's own text names none.
            self._stood = stood if isinstance(said.get("filePath"), str) else None
            return
        errors = said.get("errors")
        if said.get("ok") is not False or not isinstance(errors, list):
            raise EngineFault("diagram", str(said))
        why = "; ".join(map(str, errors))
        if "\n" in given.strip():
            why = f"the diagram does not parse: {why}"
        elif os.path.exists(os.path.join(stood, given)) and given:
            why = f"the diagram in {given!r} cannot be read: {why}"
        else:  # What names no file is read as the text of a diagram: a path misspelt is told so, before what the parser made of it.
            why = f"{given!r} is no file from {stood}, and no text of a class diagram: {why}"
        raise ArchConfigError(why, reason="diagram-not-read", subject="diagram")

    def _seen_from(self, here: str, stood: str, args: Sequence[Any]) -> list[Any]:
        return [seen_from(here, stood, args[0])]


class Mermaid(Dialect):
    """What eess-mermaid gives the runtime of its rules."""

    package = "@nielspeter/eess-mermaid"
    host = host(SPELLING)

    def __init__(self) -> None:
        self._engine: eess_binding.Engine | None = None

    def __reduce__(self) -> str:
        """Each process has its own, which is this one's name: a rule says its diagram by its text or its folder, so any process judges it."""
        return "HOOK"

    @property
    def engine(self) -> eess_binding.Engine:
        if self._engine is None:
            self._engine = eess_binding.Engine()
        return self._engine

    def writing(self) -> Writing:
        return Writing(placed=True)

    def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader | None:
        """The classes of the rule's diagram, which the engine names by their place in it: read of the engine once, when it first
        asks of one, from the folder the rule is judged in. The engine has no finding for a "cannot judge" here, so one refuses the
        rule by name."""
        held: list[Element] = []

        def element(sent: Any) -> Element:
            if not held:
                held.extend(_classes(plan, writing.here))
            if type(sent) is not int or not 0 <= sent < len(held):
                raise EngineFault("element-not-read", f"the engine named the class {sent!r}, and the diagram draws {len(held)}")
            return held[sent]

        return Reader(element, causes=lambda call: False)

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        """The request a rule is judged by. `context` asks for the receipt and the rule as the kernel's terminal takes them."""
        return _request("rule", writing.here, plan=dict(plan), context=True, host=self.host)

    def selecting(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any] | None:
        """What `select()` asks: the classes the rule's filters admit, by their places in the diagram."""
        return _request("rule", writing.here, plan=dict(plan), select=True, host=self.host)

    def selected(self, said: Mapping[str, Any], plan: Mapping[str, Any], writing: Writing) -> tuple[list[Element], bool]:
        places = said.get("elements")
        if not isinstance(places, list) or type(said.get("sourceEmpty")) is not bool:
            raise EngineFault("no-selection", f"`select()` was asked, and the answer says not both what was admitted and whether the diagram draws anything: {str(said)[:200]}")
        reader = self.reader(plan, writing)
        if reader is None:
            raise EngineFault("no-selection", "the dialect reads no element that its engine names")
        return [reader.element(place) for place in places], said["sourceEmpty"]

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        described = asked(self.engine.judge, _request("rule", writing.here, plan=dict(plan), describe=True), "(no id)").get("described")
        return described.get("rule") if isinstance(described, Mapping) else None


def mermaid_parser() -> NoReturn:
    """Refused here by name: whether Mermaid takes a text is asked of its own npm package, which only Node runs, and
    no process is started for it."""
    __tracebackhide__ = True
    raise Refused(
        "mermaid_parser()", "rule-kind-not-ported",
        "it asks the npm package `mermaid`, which only Node runs. A class diagram is read here by eess's own grammar: "
        'write `classes(diagram("docs/a.mmd"))`, or keep the rule that asks Mermaid itself in a rule file in TypeScript')


def _classes(plan: Mapping[str, Any], here: str) -> list[Element]:
    """Every class of the diagram a rule's plan names, in the order the diagram draws them. A finding of a function's names the
    diagram's file, where it is one, and its first line: a class is told of by its name."""
    from eess_mermaid._builder import DiagramClass  # the generated record, whose module imports this one

    try:
        [made] = plan["chain"][0]["args"][0]["chain"]
        read = asked(HOOK.engine.judge, _request("diagram", here, input=str(made["args"][0])), "diagram")
        if read.get("ok") is not True:
            raise ValueError(str(read.get("errors")))
        drawn = asked(HOOK.engine.judge, _request("read", here, what="classes", text=read["source"]), "diagram")
        if drawn.get("ok") is not True:
            raise ValueError(str(drawn))
        file = read.get("filePath")
        file = os.path.join(here, file) if isinstance(file, str) else "(a diagram's text)"
        return [Element(record, file, 1, record.name) for record in map(DiagramClass._of, drawn["value"])]
    except (KeyError, IndexError, TypeError, ValueError) as lacking:
        raise EngineFault("element-not-read", f"the classes of the rule's diagram could not be read: {lacking!r}") from None


#: eess-mermaid's engine, and the form of its answers that is read here.
_ASKER = Asker("eess-mermaid", answers=1)


def _request(op: str, here: str, **members: object) -> dict[str, Any]:
    return _ASKER.request(op, cwd=here, **members)


#: The one hook of every rule of eess-mermaid's: what a rule judges is its diagram, which its plan names.
HOOK = Mermaid()
