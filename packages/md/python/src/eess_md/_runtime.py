"""eess-md's hook into eess's runtime (`eess.internal`, ADR-027 clause 2; plan 0686, task 82), written by hand once: the engine
its rules are asked of, the corpora it holds for them, what it refuses of a step as it is written, and the values of eess-md's that
its functions make. How a rule is held, written into its plan and judged by its terminals is the runtime's, one for every dialect.

A corpus is read as it is made, at the author's line, and is what it was then: a rule judges the files as `corpus()` found them. The
engine holds it by a ticket, which each request says beside the key of what was read, so that a rule is judged on its own corpus or on
none. Standard library, `eess` and `eess_binding` only."""

from __future__ import annotations

import os
import weakref
from collections import deque
from collections.abc import Mapping
from typing import Any, NoReturn

import eess_binding
from eess import ArchConfigError, EngineFault, Receipt, Refused
from eess.internal import Dialect, Made, Value, Writing, asked, host, preset, refusing, register_source_text, seen_from

from eess_md._steps import SPELLING

__all__ = ["HOOK", "AnchorRule", "Corpus", "ParsedCodeBlocks", "Vocabulary"]

__tracebackhide__ = refusing

#: Who writes the rules, and what opens a comment in the files they judge: a waiver is written `<!-- eess-exclude <id>: <why> -->`.
WRITTEN = host(SPELLING, comment="<!--")

#: The tickets of the corpora that are gone. A finaliser runs wherever Python collects, inside another request of this thread's
#: too, so it only leaves the ticket here, and the next request gives it back.
_LEFT: deque[int] = deque()


class Corpus(Value):
    """The Markdown a rule judges: `corpus()` of files, or `corpus_from_text()` of texts."""

    #: The folder it was read from, whole, and as its author named it; none of either, of texts.
    _root: str | None = None
    _cwd: str | None = None

    def __init__(self, made: Made) -> None:
        __tracebackhide__ = True
        super().__init__(made)
        [call] = made.chain()
        if call["name"] == "corpus":
            # The engine keeps the corpus by its whole path, which is the same wherever the process stands when a rule asks more of it.
            self._stood, self._cwd = os.getcwd(), call["args"][0].get("cwd")
            # An empty text is the engine's to refuse.
            self._root = self._cwd if self._cwd == "" else os.path.join(self._stood, self._cwd or "")
        self._ticket, self._key = _loaded(call, self._root)
        # Not at the end of the process, which holds nothing after it.
        weakref.finalize(self, _LEFT.append, self._ticket).atexit = False

    def named(self, whole: str, here: str) -> str:
        """A file of this corpus, as it is named where the process stands in `here`: by the `cwd` its author wrote, and by its whole
        path where he wrote none or a whole one."""
        if self._root is None or self._stood is None or self._cwd is None or os.path.isabs(self._cwd):
            return whole
        name = self._cwd if here == self._stood else seen_from(here, self._stood, self._cwd)
        # A rule of the engine's keeps the folder as it was written (`./docs/a.md`), and `adr_enforcement()` does not, as in TypeScript.
        written, normal = self._root.rstrip("/"), os.path.normpath(self._root).rstrip("/")
        if whole.startswith(f"{written}/"):
            return name.rstrip("/") + whole[len(written):]
        return os.path.normpath(name + whole[len(normal):]) if whole.startswith(f"{normal}/") else whole

    def in_plan(self, writing: Writing) -> dict[str, Any]:
        """A request names it; a plan that is read says the call that made it, as every host's does."""
        return writing.corpus(self) if isinstance(writing, _Naming) else super().in_plan(writing)

    def __reduce__(self) -> NoReturn:
        raise TypeError("a corpus is held by the process that loaded it, so neither it nor a rule about it can be sent to another: "
                        "make it in the process that judges, as a worker that imports the rule file does")


class Vocabulary(Value):
    """The words a value may be (`vocabulary()`)."""


class ParsedCodeBlocks(Value):
    """The code blocks of a corpus, each with a parser's verdict (`parse_code_blocks()`)."""


class AnchorRule(Value):
    """How a renderer makes the anchors of a page (`github_anchors()`); one of your own is an `AnchorRuleDict`."""


class _Naming(Writing):
    """A plan for the engine: each corpus is a name of this plan's, `c0` the first, and the request says what it is."""

    def __init__(self) -> None:
        super().__init__()
        self._corpora: list[Corpus] = []

    def corpus(self, corpus: Corpus) -> dict[str, Any]:
        at = next((at for at, each in enumerate(self._corpora) if each is corpus), None)
        if at is None:
            at = len(self._corpora)
            self._corpora.append(corpus)
        return {"corpus": f"c{at}"}

    def file(self, whole: str) -> str:
        """The file of a finding, which is one of the corpus the rule is about, the first its plan names, and never of a corpus whose
        words it reads (`vocabulary()`): named as TypeScript names it, by the `cwd` that corpus was given."""
        return self._corpora[0].named(whole, self.here) if self._corpora else whole

    def corpora(self) -> dict[str, dict[str, Any]]:
        """What each name is: its ticket, which another process counts too, and the key of what was read."""
        return {f"c{at}": {"ticket": each._ticket, "key": each._key} for at, each in enumerate(self._corpora)}


class Markdown(Dialect):
    """What eess-md gives the runtime of its rules."""

    package = "@nielspeter/eess-md"
    host = WRITTEN

    def __init__(self) -> None:
        self._engine: eess_binding.Engine | None = None

    def __reduce__(self) -> str:
        """Each process has its own, which is this one's name: so what a rule cannot be sent for is its corpus, which says so."""
        return "HOOK"

    @property
    def engine(self) -> eess_binding.Engine:
        """The engine handle its rules are asked of, the corpora that nothing holds any more given back first."""
        if self._engine is None:
            self._engine = eess_binding.Engine()
        while _LEFT:
            try:
                ticket = _LEFT.popleft()
            except IndexError:  # another thread gave the last one back
                break
            try:
                asked(self._engine.judge, _request("release", ticket=ticket), "a corpus")
            except Refused as refused:
                # A forked process that cannot judge can give nothing back either, and what is asked of it next says so by its own name.
                if refused.reason != eess_binding.FORKED:
                    raise
        return self._engine

    def writing(self) -> Writing:
        return _Naming()

    def refused(self, plan: Mapping[str, Any], writing: Writing) -> str | None:
        """What eess-md's engine refuses of the step, asked where the TypeScript builder asks it."""
        __tracebackhide__ = True
        said = asked(self.engine.judge, _judging("validate", plan, writing), _written(plan))
        refused = said.get("refused")
        if isinstance(refused, str):
            return refused
        # It takes the step, or declines the chain (`judged` false), which it says of the rule when that is judged.
        if said.get("judged") is not False and said.get("output") != {"ok": True}:
            raise EngineFault("validate", str(said))
        return None

    def preset(self, made: Made) -> Receipt:
        """What a preset finds, judged as it is called."""
        __tracebackhide__ = True
        writing = self.writing()
        plan = {"chain": made.chain(writing)}
        options: dict[str, Any] = next(iter(plan["chain"][0]["args"][1:]), {})
        return preset(self, {**_judging("preset", plan, writing), "context": True}, writing, _written(plan), options)

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        """The request a rule is judged by. `context` asks for the receipt and the rule as the kernel's terminal takes them."""
        return {**_judging("rule", plan, writing), "context": True}

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        output = asked(self.engine.judge, _judging("describe", {**plan, "as": "rule"}, writing), "(no id)").get("output")
        return output.get("rule") if isinstance(output, Mapping) else None


def _request(op: str, **members: object) -> dict[str, Any]:
    return {"version": "eess-plan/1", "dialect": "eess-md", "op": op, "cwd": os.getcwd(), **members}


def _judging(kind: str, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
    corpora = writing.corpora() if isinstance(writing, _Naming) else {}
    return _request("judge", cwd=writing.here, kind=kind, plan=dict(plan), corpora=corpora, host=WRITTEN)


def _written(plan: Mapping[str, Any]) -> str:
    """The last step of `plan`, as Python writes its name."""
    name = str(plan["chain"][-1]["name"])
    return SPELLING.get(name, name)


def _loaded(call: Mapping[str, Any], folder: str | None) -> tuple[int, str]:
    """The corpus a call of `corpus()`, read from `folder`, or of `corpus_from_text()` says, held by the engine: its ticket, and the
    key of what was read. What it refuses of one is raised in its words."""
    __tracebackhide__ = True
    name, args = SPELLING.get(call["name"], call["name"]), call["args"]
    text = call["name"] == "corpusFromText"
    options: dict[str, Any] = dict(args[1] if text and len(args) > 1 else {} if text else args[0])
    root = options.pop("root", None)
    options.pop("cwd", None)
    if text:
        load = _request("load", root=root, texts=args[0], options=options, host=WRITTEN)
    else:
        # `walk`: the folders the engine does not enter are its own to list, for a copy here would be another verdict where the two part.
        load = _request("load", root=folder, walk=True, options=options, host=WRITTEN)
    said = asked(HOOK.engine.judge, load, name)
    if said.get("ok") is not True:
        why = said.get("refused", said.get("reason", f"{said.get('unreadable')} could not be read"))
        raise ArchConfigError(str(why), reason="corpus-not-taken", subject=name)
    ticket, key, at = said.get("ticket"), said.get("key"), said.get("root")
    if not isinstance(ticket, int) or not isinstance(key, str) or not isinstance(at, str):
        raise EngineFault("load", str(said))
    try:
        if text:
            _registered(name, at, args[0], root is not None)
    except BaseException:
        _LEFT.append(ticket)
        raise
    return ticket, key


def _registered(name: str, root: str, texts: Mapping[str, str], given: bool) -> None:
    """The texts registered, for a comment that waives a finding of theirs is read from them. The remedy of a root is added where
    the author gave one: there is none for a root the texts name themselves."""
    __tracebackhide__ = True
    try:
        register_source_text(root, texts)
    except ArchConfigError as refused:
        remedy = (" If the cause is the root you set: leave `root` unset, so the texts name their own root, or name a root that does "
                  "not exist and is used for one map only.") if given else ""
        raise ArchConfigError(f"{name}: {refused}{remedy}", reason=refused.reason, subject=name) from None


#: The one hook of every rule of eess-md's: what a rule judges is its corpus, which its plan names.
HOOK = Markdown()
