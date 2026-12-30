"""eess-gherkin's hook into eess's runtime (`eess.internal`, ADR-027 clause 2; plan 0686, task 82), written by hand once: the engine
its rules are asked of, and the feature files they judge. How a rule is held, written into its plan and judged by its terminals is
the runtime's, one for every dialect. Standard library, `eess` and `eess_binding` only."""

from __future__ import annotations

import os
from collections.abc import Mapping
from typing import TYPE_CHECKING, Any

import eess_binding
from eess import ArchConfigError, EngineFault
from eess.internal import Asker, Dialect, Element, Made, Reader, Value, Writing, asked, host, refusing

from eess_gherkin._steps import SPELLING

if TYPE_CHECKING:
    from eess_gherkin._builder import GherkinScenario

__all__ = ["HOOK", "FeatureSet"]

__tracebackhide__ = refusing


class FeatureSet(Value):
    """The feature files a rule judges (`features()`)."""

    def __init__(self, made: Made) -> None:
        __tracebackhide__ = True
        super().__init__(made)
        [call] = made.chain()
        options: Mapping[str, Any] = call["args"][0]
        self._stood = os.getcwd()
        # An empty text is the engine's to refuse: it takes one for the folder the process runs in (bug 0922).
        said = asked(HOOK.engine.judge, _request("features", self._stood, root=options.get("cwd"), roots=options["roots"]), "features")
        if "error" in said:
            raise ArchConfigError(f"the feature files could not be read: {said['error']}", reason="features-not-read", subject="features")
        if not isinstance(said.get("features"), list):
            raise EngineFault("features", str(said))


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
        return Writing(placed=True)

    def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader | None:
        """The scenarios of the rule's feature set, which the engine names by their place among them: read of the engine once, when
        it first asks of one, from the folder the rule is judged in. The engine has no finding for a "cannot judge" here, so one
        refuses the rule by name."""
        held: list[GherkinScenario] = []

        def element(sent: Any) -> Element:
            if not held:
                held.extend(_scenarios(plan, writing.here))
            if type(sent) is not int or not 0 <= sent < len(held):
                raise EngineFault("element-not-read", f"the engine named the scenario {sent!r}, and the feature files hold {len(held)}")
            scenario = held[sent]
            return Element(scenario, scenario.file, scenario.line, scenario.title)

        return Reader(element, causes=lambda call: False)

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        """The request a rule is judged by. `context` asks for the receipt and the rule as the kernel's terminal takes them."""
        return _request("rule", writing.here, plan=dict(plan), context=True, host=self.host)

    def selecting(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any] | None:
        """What `select()` asks: the scenarios the rule's filters admit, by their places in the feature set."""
        return _request("rule", writing.here, plan=dict(plan), select=True, host=self.host)

    def selected(self, said: Mapping[str, Any], plan: Mapping[str, Any], writing: Writing) -> tuple[list[Element], bool]:
        places = said.get("elements")
        if not isinstance(places, list) or type(said.get("sourceEmpty")) is not bool:
            raise EngineFault("no-selection", f"`select()` was asked, and the answer says not both what was admitted and whether the feature files hold anything: {str(said)[:200]}")
        reader = self.reader(plan, writing)
        if reader is None:
            raise EngineFault("no-selection", "the dialect reads no element that its engine names")
        return [reader.element(place) for place in places], said["sourceEmpty"]

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        described = asked(self.engine.judge, _request("rule", writing.here, plan=dict(plan), describe=True), "(no id)").get("described")
        return described.get("rule") if isinstance(described, Mapping) else None


def _scenarios(plan: Mapping[str, Any], here: str) -> list[GherkinScenario]:
    """Every scenario of the feature set a rule's plan names, in the engine's order: feature by feature, as each file writes them."""
    from eess_gherkin._builder import GherkinScenario  # the generated record, whose module imports this one

    try:
        [made] = plan["chain"][0]["args"][0]["chain"]
        options = made["args"][0]
        said = asked(HOOK.engine.judge, _request("features", here, root=options.get("cwd"), roots=options["roots"]), "features")
        return [GherkinScenario._of(scenario) for feature in said["features"] for scenario in feature["scenarios"]]
    except (KeyError, IndexError, TypeError, ValueError) as lacking:
        raise EngineFault("element-not-read", f"the scenarios of the rule's feature files could not be read: {lacking!r}") from None


#: eess-gherkin's engine, and the form of its answers that is read here.
_ASKER = Asker("eess-gherkin", answers=1)


def _request(op: str, here: str, **members: object) -> dict[str, Any]:
    return _ASKER.request(op, cwd=here, **members)


#: The one hook of every rule of eess-gherkin's: what a rule judges is its feature set, which its plan names.
HOOK = Gherkin()
