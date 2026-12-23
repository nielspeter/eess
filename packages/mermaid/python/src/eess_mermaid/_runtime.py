"""eess-mermaid's hook into eess's runtime (`eess.internal`, ADR-027 clause 2; plan 0686, task 82), written by hand once: the engine
its rules are asked of, and the class diagram they judge. How a rule is held, written into its plan and judged by its terminals is
the runtime's, one for every dialect. Standard library, `eess` and `eess_binding` only."""

from __future__ import annotations

import os
from collections.abc import Mapping
from typing import Any, NoReturn

import eess_binding
from eess import ArchConfigError, EngineFault, Refused
from eess.internal import Dialect, Made, Value, Writing, asked, host, refusing

from eess_mermaid._steps import SPELLING

__all__ = ["HOOK", "Diagram", "mermaid_parser"]

__tracebackhide__ = refusing


class Diagram(Value):
    """The class diagram a rule judges (`diagram()`)."""

    def __init__(self, made: Made) -> None:
        __tracebackhide__ = True
        super().__init__(made)
        [call] = made.chain()
        given = str(call["args"][0])
        # A path is read from this folder wherever the process stands when a rule is judged.
        self._folder = os.getcwd()
        said = asked(HOOK.engine.judge, _request("diagram", self._folder, input=given), "diagram")
        if said.get("ok") is True:
            return
        errors = said.get("errors")
        if said.get("ok") is not False or not isinstance(errors, list):
            raise EngineFault("diagram", str(said))
        why = "; ".join(map(str, errors))
        if "\n" in given.strip():
            why = f"the diagram does not parse: {why}"
        elif os.path.exists(os.path.join(self._folder, given)) and given:
            why = f"the diagram in {given!r} cannot be read: {why}"
        else:  # What names no file is read as the text of a diagram: a path misspelt is told so, before what the parser made of it.
            why = f"{given!r} is no file from {self._folder}, and no text of a class diagram: {why}"
        raise ArchConfigError(why, reason="diagram-not-read", subject="diagram")

    def in_plan(self, writing: Writing) -> dict[str, Any]:
        if isinstance(writing, _Judging):
            writing.folder = self._folder
        return super().in_plan(writing)


class _Judging(Writing):
    """A plan for the engine, and the folder its diagram was read from."""

    folder: str | None = None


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
        return _Judging()

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        """The request a rule is judged by. `context` asks for the receipt and the rule as the kernel's terminal takes them."""
        folder = writing.folder if isinstance(writing, _Judging) else None
        return _request("rule", folder, plan=dict(plan), context=True, host=self.host)

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        described = asked(self.engine.judge, _request("rule", plan=dict(plan), describe=True), "(no id)").get("described")
        return described.get("rule") if isinstance(described, Mapping) else None


def mermaid_parser() -> NoReturn:
    """Refused here by name (ADR-027 clause 5): whether Mermaid takes a text is asked of its own npm package, which only Node runs, and
    no process is started for it."""
    __tracebackhide__ = True
    raise Refused(
        "mermaid_parser()", "rule-kind-not-ported",
        "it asks the npm package `mermaid`, which only Node runs. A class diagram is read here by eess's own grammar: "
        'write `classes(diagram("docs/a.mmd"))`, or keep the rule that asks Mermaid itself in a rule file in TypeScript')


def _request(op: str, folder: str | None = None, **members: object) -> dict[str, Any]:
    return {"version": "eess-plan/1", "dialect": "eess-mermaid", "op": op, "cwd": folder or os.getcwd(), **members}


#: The one hook of every rule of eess-mermaid's: what a rule judges is its diagram, which its plan names.
HOOK = Mermaid()
