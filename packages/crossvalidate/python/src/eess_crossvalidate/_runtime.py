"""eess-crossvalidate's hook into eess's runtime (`eess.internal`, ADR-027 clause 2; plan 0686, task 82), written by hand once: the
engine its functions are asked of. It has no rules: each function judges as it is called, as a preset of any dialect does, on the
values of the two dialects it binds, each written as the call that made it. Standard library, `eess`, `eess_binding` and those
dialects only."""

from __future__ import annotations

import os
from collections.abc import Mapping
from typing import Any

import eess_binding
from eess import Receipt
from eess.internal import Dialect, Made, Writing, host, preset, refusing
from eess_gherkin import FeatureSet as FeatureSet
from eess_md import Corpus as Corpus
from eess_md._steps import SPELLING as _OF_A_CORPUS

from eess_crossvalidate._steps import SPELLING

__all__ = ["HOOK", "Corpus", "FeatureSet"]

__tracebackhide__ = refusing


class Crossvalidate(Dialect):
    """What eess-crossvalidate gives the runtime of its functions."""

    package = "@nielspeter/eess-crossvalidate"
    # What a corpus of the call's is refused with names eess-md's options, and what a function finds stands in Markdown.
    host = host({**_OF_A_CORPUS, **SPELLING}, comment="<!--")

    def __init__(self) -> None:
        self._engine: eess_binding.Engine | None = None

    @property
    def engine(self) -> eess_binding.Engine:
        if self._engine is None:
            self._engine = eess_binding.Engine()
        return self._engine

    def writing(self) -> Writing:
        return Writing(placed=True)

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        """The request a call is judged by. `context` asks for the receipt as the kernel takes it."""
        [call] = plan["chain"]
        return {"version": "eess-plan/1", "dialect": "eess-crossvalidate", "op": "call", "cwd": os.getcwd(),
                "function": call["name"], "args": call["args"], "context": True, "host": self.host}

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        """None: it has no rules, so nothing asks for the sentence of one."""
        return None

    def preset(self, made: Made) -> Receipt:
        """What a function finds, judged as it is called."""
        __tracebackhide__ = True
        writing = self.writing()
        plan = {"chain": made.chain(writing)}
        [call] = plan["chain"]
        options: dict[str, Any] = next((each for each in call["args"] if "chain" not in each), {})
        return preset(self, self.request(plan, writing), SPELLING.get(call["name"], call["name"]), options)


#: The one hook of eess-crossvalidate's functions.
HOOK = Crossvalidate()
