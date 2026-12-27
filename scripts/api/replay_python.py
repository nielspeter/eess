"""The rules of the case replay run on Python's builders (`replay-python.mjs`; plan 0686, task 82): each is an expression as an
author writes it, evaluated, and the plan the rule makes is written as a request has it, but that a corpus, a function and an
element of the author's own are named as the recorded plan names them. A corpus is loaded by the call its case records, for the
engine is asked of some steps as they are written. What it refuses is asked for in TypeScript's words, in which the cases hold it;
what Python's author reads is held by eess-md's own tests (`test_md_words.py`). No rule is judged.

It reads the rules on stdin, `[{id, corpus?, text}]`, and answers each on stdout by its id: the plan's `{chain}`, or `{threw}`, what
it was refused with; and how often the engine was `asked` of a step meanwhile, counted where a request leaves for it."""

from __future__ import annotations

import json
import sys
from collections.abc import Callable
from typing import Any

import eess
import eess.internal
import eess_binding
import eess_gherkin
import eess_md
import eess_md.rules.adr
import eess_md.rules.ledger
import eess_mermaid
from eess_md import _runtime


class Hand:
    """A function of the author's, by the number the recorded plan has it under."""

    def __init__(self, number: int) -> None:
        self.number = number

    def __call__(self, *args: object) -> Any:
        raise AssertionError("nothing is judged")


class Stage:
    """The corpora of the cases, each loaded where a rule first names it, by its own call."""

    def __init__(self, rules: list[dict[str, Any]]) -> None:
        self.calls = {rule["corpus"]: rule["text"] for rule in rules if "corpus" in rule}
        self.loaded: dict[str, eess_md.Corpus] = {}

    def held(self, corpus: str) -> eess_md.Corpus:
        if corpus not in self.loaded:
            self.loaded[corpus] = self.made(self.calls[corpus])
        return self.loaded[corpus]

    def made(self, text: str) -> Any:
        """What an author's expression makes."""
        return eval(text, {"eess": eess, "eess_gherkin": eess_gherkin, "eess_md": eess_md, "eess_mermaid": eess_mermaid, "hand": Hand, "held": self.held})


class Recorded(_runtime._Naming):
    """A plan written as the recorded one is: what it names is named by the number and the value the rule was written with."""

    def __init__(self, stage: Stage) -> None:
        super().__init__()
        self.stage = stage

    def corpus(self, corpus: eess_md.Corpus) -> dict[str, Any]:
        return {"corpus": next(name for name, loaded in self.stage.loaded.items() if loaded is corpus)}

    def function(self, call: Callable[..., object]) -> int:
        assert isinstance(call, Hand)
        return call.number

    def referred(self, value: object) -> object:
        return value


class PresetCalled(Exception):
    """A preset judges when it is called: what it was called with is its plan."""

    def __init__(self, made: eess.internal.Made) -> None:
        self.made = made


def called(made: eess.internal.Made) -> eess.Receipt:
    raise PresetCalled(made)


def planned(stage: Stage, text: str) -> dict[str, Any]:
    """The chain a rule makes, or what refused it, and how often the engine was asked of a step."""
    before = len(ASKED)
    return {**of(stage, text), "asked": len(ASKED) - before}


#: The checks of a step the engine was asked for.
ASKED: list[str] = []
JUDGE = eess_binding.Engine.judge


def counted(self: eess_binding.Engine, request: str) -> str:
    if json.loads(request).get("kind") == "validate":
        ASKED.append(request)
    return JUDGE(self, request)


def of(stage: Stage, text: str) -> dict[str, Any]:
    try:
        made = stage.made(text)
    except PresetCalled as preset:
        made = preset.made
    except eess.ArchConfigError as refused:
        return {"threw": str(refused)}
    except TypeError as refused:
        return {"threw": str(refused), "typed": True}
    if isinstance(made, eess.internal.Chain):
        return {"chain": made._chain(Recorded(stage))}
    if isinstance(made, eess_md.Corpus):  # its own call, which a rule's plan names it by
        return made.in_plan(eess.internal.Writing())
    if isinstance(made, eess.internal.InPlan):
        plan = made.in_plan(Recorded(stage))
        return plan if "chain" in plan else {"threw": "what it made has no plan"}
    return {"threw": f"what it made has no plan: {made!r}"}


def main() -> None:
    _runtime.HOOK.preset = called  # type: ignore[method-assign]
    eess_binding.Engine.judge = counted  # type: ignore[method-assign]
    _runtime.WRITTEN = {"language": "typescript", "spelling": {}}
    rules = json.load(sys.stdin)
    stage = Stage(rules)
    json.dump({rule["id"]: planned(stage, rule["text"]) for rule in rules}, sys.stdout)


main()
