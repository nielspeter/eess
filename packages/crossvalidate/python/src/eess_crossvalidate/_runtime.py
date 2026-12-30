"""eess-crossvalidate's hook into eess's runtime (`eess.internal`, ADR-027 clause 2; plan 0686, tasks 82 and 120), written by hand
once: the engine its functions are asked of, and how that engine's calls of a function of the author's are read. It has no rules:
each function judges as it is called, as a preset of any dialect does, on the values of the two dialects it binds, each written as
the call that made it. A function of the author's (`entity=`, `extract=`) is asked by the runtime's one dispatcher, as a rule's is:
this says only what it is handed and what its place takes, for the engine reads an answer of another kind as none, which would
pass a document or a line over in silence. Standard library, `eess`, `eess_binding` and those dialects only."""

from __future__ import annotations

import json
from collections.abc import Callable, Mapping
from typing import Any

import eess_binding
from eess import EngineFault, Receipt
from eess.internal import Asker, Dialect, Element, Made, Reader, Writing, host, preset, refusing
from eess_gherkin import FeatureSet as FeatureSet
from eess_md import Corpus as Corpus
from eess_md import MdDocument as MdDocument
from eess_md.internal import SPELLING as _OF_A_CORPUS
from eess_md.internal import element as _of_a_corpus

from eess_crossvalidate._steps import SPELLING

__all__ = ["ASKER", "HOOK", "Corpus", "FeatureSet", "MdDocument"]

__tracebackhide__ = refusing

#: eess-crossvalidate's engine, and the form of its answers that is read here.
ASKER = Asker("eess-crossvalidate", answers=1)


def _entity(answer: object) -> str | None:
    """What `entity=` answers of a document: the name of its entity, or `None` where it describes none."""
    return None if answer is None or type(answer) is str else "neither the name of an entity, a text, nor `None`"


def _citations(answer: object) -> str | None:
    """What `extract=` answers of a line: a list of its citations, each a dict of a `path` and, where it names a scenario, its
    `title`, both texts. A key of another name is none of the two misspelt, and a citation without it would cite less. It is asked
    of the answer as it is sent (`Reader.takes`), so each is a plain `dict` or none: what another mapping, or a `get()` of the
    author's own, would say of itself is not what the engine reads."""
    if not isinstance(answer, (list, tuple)):
        return "no list of citations, which is `[]` for a line that cites nothing"
    for one in answer:
        if type(one) is not dict or type(one.get("path")) is not str:
            return 'no list of citations, each a dict with its `"path"`, a text'
        if not one.keys() <= {"path", "title"} or type(one.get("title", "")) is not str:
            return 'no list of citations, each a dict of a `"path"` and, where it names a scenario, a `"title"`, both texts and nothing else'
    return None


#: What each option that is a function of the author's is to answer.
_PLACES: dict[str, Callable[[object], str | None]] = {"entity": _entity, "extract": _citations}


class _Asking(Writing):
    """The plan of one call: it keeps the corpora the call was given, for a function is handed their documents, and what each
    function of the author's is in the call."""

    def __init__(self) -> None:
        super().__init__(placed=True)
        self.corpora: list[Corpus] = []
        self.places: dict[int, Callable[[object], str | None]] = {}

    def value(self, value: Any) -> Any:
        if isinstance(value, Corpus):
            self.corpora.append(value)
        return super().value(value)


def _argument(sent: Any, corpus: Corpus | None) -> object:
    """What a function is asked about, as the engine names it: a document of the call's corpus by its path, as eess-md's record of
    it, whole; or a line of prose, a text. Anything else is a fault, never a value."""
    if isinstance(sent, str):
        shown = sent.strip()
        return Element(sent, "", 0, f"the line {json.dumps(shown if len(shown) <= 80 else f'{shown[:79]}…', ensure_ascii=False)}")
    if isinstance(sent, dict) and [*sent] == ["document"] and isinstance(sent["document"], str):
        return _of_a_corpus({"$document": sent["document"]}, corpus)
    raise EngineFault("element-not-read", f"the engine asked a function about what is neither a document nor a line: {str(sent)[:200]}")


def _no_element(sent: Any) -> Element:
    raise EngineFault("host-call-not-known", "the engine asked a function of one element at a time, and eess-crossvalidate's are plain functions")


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
        return _Asking()

    def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader | None:
        """A function is handed a document of the first corpus the call was given, or a line; its answer is held to its place."""
        if not isinstance(writing, _Asking):
            return None
        corpus = writing.corpora[0] if writing.corpora else None
        places = writing.places

        def takes(number: int, answer: object) -> str | None:
            place = places.get(number)
            if place is None:
                raise EngineFault("host-call-not-known", f"the engine called the function {number}, and the call does not say what it is")
            return place(answer)

        return Reader(_no_element, lambda sent: _argument(sent, corpus), takes=takes)

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        """The request a call is judged by. `context` asks for the receipt as the kernel takes it."""
        [call] = plan["chain"]
        return ASKER.request("call", cwd=writing.here, function=call["name"], args=call["args"], context=True, host=self.host)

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
        for name, given in options.items():
            # A function of the author's, by the number the plan names it by: what a refusal calls it, and what it is to answer.
            if isinstance(given, Mapping) and type(given.get("host")) is int and isinstance(writing, _Asking):
                writing.roles[given["host"]] = f"the function given as `{SPELLING.get(name, name)}`"
                if name in _PLACES:
                    writing.places[given["host"]] = _PLACES[name]
            elif name in _PLACES:
                # One that a function of eess's made is written as its call, which the engine reads as the option left out.
                raise TypeError(f"`{SPELLING.get(name, name)}` takes a function of yours, and was given what the engine would read as no function at all")
        return preset(self, self.request(plan, writing), writing, SPELLING.get(call["name"], call["name"]), options, plan)


#: The one hook of eess-crossvalidate's functions.
HOOK = Crossvalidate()
