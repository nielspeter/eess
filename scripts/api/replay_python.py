"""The rules of the case replay run on Python's builders (`replay-python.mjs`; plan 0686, task 82): each is an expression as an
author writes it, evaluated, and the plan the rule makes is written as a request has it, but that a corpus, a function and an
element of the author's own are named as the recorded plan names them. Nothing is judged.

It reads the rules on stdin, `[{id, corpus?, text}]`, and answers each on stdout by its id: the plan's chain, or `{threw}`, what it
was refused with."""

from __future__ import annotations

import json
import sys
from collections.abc import Callable
from typing import Any

import eess
import eess.internal
import eess_gherkin
import eess_md
import eess_md.rules.adr
import eess_md.rules.ledger
from eess_md import _runtime


class Hand:
    """A function of the author's, by the number the recorded plan has it under."""

    def __init__(self, number: int) -> None:
        self.number = number

    def __call__(self, *args: object) -> Any:
        raise AssertionError("nothing is judged")


class Recorded(eess.internal.Writing):
    """A plan written as the recorded one is: what it names is named by the number and the value the rule was written with."""

    def function(self, call: Callable[..., object]) -> int:
        assert isinstance(call, Hand)
        return call.number

    def referred(self, value: object) -> object:
        return value


class Held(eess_md.Corpus):
    """The corpus a plan names by its id."""

    def __init__(self, corpus: str) -> None:
        self.corpus = corpus

    def in_plan(self, writing: eess.internal.Writing) -> dict[str, Any]:
        return {"corpus": self.corpus}


class PresetCalled(Exception):
    """A preset judges when it is called: what it was called with is its plan."""

    def __init__(self, made: eess.internal.Made) -> None:
        self.made = made


def called(made: eess.internal.Made) -> eess.Receipt:
    raise PresetCalled(made)


def planned(text: str) -> object:
    """The chain a rule makes, or what refused it."""
    try:
        made = eval(text, {"eess": eess, "eess_gherkin": eess_gherkin, "eess_md": eess_md, "hand": Hand, "held": Held})
    except PresetCalled as preset:
        made = preset.made
    except eess.ArchConfigError as refused:
        return {"threw": str(refused)}
    except TypeError as refused:
        return {"threw": str(refused), "typed": True}
    if isinstance(made, eess.internal.Chain):
        return made._chain(Recorded())
    if isinstance(made, eess.internal.InPlan):
        return made.in_plan(Recorded()).get("chain", {"threw": "what it made has no plan"})
    return {"threw": f"what it made has no plan: {made!r}"}


def main() -> None:
    _runtime.HOOK.preset = called  # type: ignore[method-assign]
    json.dump({rule["id"]: planned(rule["text"]) for rule in json.load(sys.stdin)}, sys.stdout)


main()
