"""eess-gherkin's hook into eess's runtime (`eess.internal`, ADR-027 clause 2; plan 0686, task 82), written by hand once: the engine
its rules are asked of, and the feature files they judge. How a rule is held, written into its plan and judged by its terminals is
the runtime's, one for every dialect. Standard library, `eess` and `eess_binding` only."""

from __future__ import annotations

import os
from collections.abc import Mapping
from typing import Any

import eess_binding
from eess import ArchConfigError, EngineFault
from eess.internal import Dialect, Made, Value, Writing, asked, host, refusing

from eess_gherkin._steps import SPELLING

__all__ = ["HOOK", "FeatureSet"]

__tracebackhide__ = refusing


class FeatureSet(Value):
    """The feature files a rule judges (`features()`)."""

    def __init__(self, made: Made) -> None:
        __tracebackhide__ = True
        super().__init__(made)
        [call] = made.chain()
        options: Mapping[str, Any] = call["args"][0]
        folder = options.get("cwd")
        # Read from this folder wherever the process stands when a rule is judged. An empty text is the engine's to refuse, and is
        # handed on as it is: it takes one for the folder the process runs in (bug 0922).
        self._root = os.path.join(os.getcwd(), folder or "")
        said = asked(HOOK.engine.judge, _request("features", root=folder and self._root, roots=options["roots"]), "features")
        if "error" in said:
            raise ArchConfigError(f"the feature files could not be read: {said['error']}", reason="features-not-read", subject="features")
        if not isinstance(said.get("features"), list):
            raise EngineFault("features", str(said))

    def in_plan(self, writing: Writing) -> dict[str, Any]:
        """A plan the engine judges says the folder that was read; one that is read says the call as its author wrote it."""
        plan = super().in_plan(writing)
        if isinstance(writing, _Judging):
            [call] = plan["chain"]
            return {"chain": [{**call, "args": [{**call["args"][0], "cwd": self._root}]}]}
        return plan


class _Judging(Writing):
    """A plan for the engine."""


class Gherkin(Dialect):
    """What eess-gherkin gives the runtime of its rules."""

    package = "@nielspeter/eess-gherkin"
    host = host(SPELLING)

    def __init__(self) -> None:
        self._engine: eess_binding.Engine | None = None

    def __reduce__(self) -> str:
        """Each process has its own, which is this one's name: a rule says its files by their folder, so any process judges it."""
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
        return _request("rule", plan=dict(plan), context=True, host=self.host)

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        described = asked(self.engine.judge, _request("rule", plan=dict(plan), describe=True), "(no id)").get("described")
        return described.get("rule") if isinstance(described, Mapping) else None


def _request(op: str, **members: object) -> dict[str, Any]:
    return {"version": "eess-plan/1", "dialect": "eess-gherkin", "op": op, "cwd": os.getcwd(), **members}


#: The one hook of every rule of eess-gherkin's: what a rule judges is its feature set, which its plan names.
HOOK = Gherkin()
