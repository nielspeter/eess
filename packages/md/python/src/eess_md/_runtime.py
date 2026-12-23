"""eess-md's hook into eess's runtime (`eess.internal`, ADR-027 clause 2; plan 0686, task 82), written by hand once: the engine
its rules are asked of, what that refuses of a step as it is written, and the values of eess-md's that its functions make. How a
rule is held, written into its plan and judged by its terminals is the runtime's, one for every dialect.

A rule is written here and not judged yet: its terminals, and the presets, are refused by name until the corpus a plan names is
held for it (plan 0686, task 82). Standard library, `eess` and `eess_binding` only."""

from __future__ import annotations

import json
import os
from collections.abc import Mapping
from typing import Any, NoReturn

import eess_binding
from eess import ArchConfigError, EngineFault, Receipt
from eess.internal import Dialect, Made, Value, refusing

from eess_md._steps import SPELLING

__all__ = ["HOOK", "AnchorRule", "Corpus", "ParsedCodeBlocks", "Vocabulary"]

__tracebackhide__ = refusing


class Corpus(Value):
    """The Markdown a rule judges: `corpus()` of files, or `corpus_from_text()` of texts."""


class Vocabulary(Value):
    """The words a value may be (`vocabulary()`)."""


class ParsedCodeBlocks(Value):
    """The code blocks of a corpus, each with a parser's verdict (`parse_code_blocks()`)."""


class AnchorRule(Value):
    """How a renderer makes the anchors of a page (`github_anchors()`); one of your own is an `AnchorRuleDict`."""


class Markdown(Dialect):
    """What eess-md gives the runtime of its rules."""

    package = "@nielspeter/eess-md"
    spelling = SPELLING

    def __init__(self) -> None:
        self._engine: eess_binding.Engine | None = None

    @property
    def engine(self) -> eess_binding.Engine:
        if self._engine is None:
            self._engine = eess_binding.Engine()
        return self._engine

    def refused(self, plan: Mapping[str, Any]) -> str | None:
        """What eess-md refuses of the step, asked of its engine at every step: which steps it checks is the engine's to know."""
        request = {"version": "eess-plan/1", "dialect": "eess-md", "op": "judge", "kind": "validate", "cwd": os.getcwd(), "plan": dict(plan)}
        answer = eess_binding.answered(eess_binding.judge(json.dumps(request)))
        said = json.loads(answer["stdout"]) if "stdout" in answer else {}
        refused = said.get("refused")
        if isinstance(refused, str):
            return refused
        # It takes the step, or declines the chain (`judged` false), which it says of the rule when that is judged.
        if said.get("judged") is not False and said.get("output") != {"ok": True}:
            raise EngineFault("validate", str(answer.get("detail", said or answer)))
        return None

    def preset(self, made: Made) -> Receipt:
        """What a preset finds, judged as it is called."""
        _not_judged(made.chain()[0]["name"])

    def request(self, plan: Mapping[str, Any]) -> dict[str, Any]:
        _not_judged(plan["chain"][0]["name"])

    def describing(self, plan: Mapping[str, Any]) -> dict[str, Any]:
        _not_judged(plan["chain"][0]["name"])


def _not_judged(name: str) -> NoReturn:
    raise ArchConfigError(f"`{SPELLING.get(name, name)}`: this version of eess-md for Python writes rules and judges none yet, so nothing was checked",
                          reason="not-judged-yet", subject=SPELLING.get(name, name))


#: The one hook of every rule of eess-md's: what a rule judges is its corpus, which its plan names.
HOOK = Markdown()
