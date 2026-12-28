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
from collections.abc import Callable, Mapping
from typing import Any, NoReturn

import eess_binding
from eess import ArchConfigError, EngineFault, Receipt, Refused
from eess.internal import Dialect, Element, Made, Reader, Value, Writing, asked, host, preset, refusing, register_source_text, seen_from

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
        self._ticket, self._key, self._documents = _loaded(call, self._root)
        #: What the engine read of each document a function was handed, by its path: asked once, for the corpus does not change.
        self._read: dict[str, dict[str, Any]] = {}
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

    #: What to write where a list of words is given in its place.
    of_a_list = "vocabulary(c, terms=[…])"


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

    def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader | None:
        """The elements of the corpus the rule is about, the first its plan names, as the engine sends each: a document by its path, any
        other by what was read of it. What the engine does with a "cannot judge" is its own in every reading: an unsuppressable finding."""
        corpus = writing._corpora[0] if isinstance(writing, _Naming) and writing._corpora else None
        return Reader(lambda sent: _element(sent, corpus), lambda sent: _argument(sent, corpus, writing))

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

    def selecting(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any] | None:
        """What `select()` asks: the elements the rule's filters admit, each as the engine sends one to a function."""
        return _judging("select", plan, writing)

    def selected(self, said: Mapping[str, Any], plan: Mapping[str, Any], writing: Writing) -> tuple[list[Element], bool]:
        output = said.get("output")
        sent = output.get("elements") if isinstance(output, Mapping) else None
        if not isinstance(output, Mapping) or not isinstance(sent, list) or type(output.get("sourceEmpty")) is not bool:
            raise EngineFault("no-selection", f"`select()` was asked, and the answer says not both what was admitted and whether the corpus holds anything: {str(said)[:200]}")
        corpus = writing._corpora[0] if isinstance(writing, _Naming) and writing._corpora else None
        return [_element(one, corpus) for one in sent], output["sourceEmpty"]

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        output = asked(self.engine.judge, _judging("describe", {**plan, "as": "rule"}, writing), "(no id)").get("output")
        return output.get("rule") if isinstance(output, Mapping) else None


#: The record of each element but a document, by a member the engine sends of it alone, and what a finding names one by.
_RECORDS: tuple[tuple[str, str, Callable[[Any], str]], ...] = (
    ("url", "MdLink", lambda link: str(link.url)),
    ("groups", "MdMention", lambda mention: str(mention.text)),
    ("startLine", "MdPointer", lambda pointer: str(pointer.raw)),
    ("cells", "MdRow", lambda row: f"row {row.row_index + 1}"),
    ("depth", "MdSectionElement", lambda section: str(section.name)),
    ("mark", "MdTaskItem", lambda box: str(box.text)),
    ("form", "MdTerm", lambda term: str(term.value)),
    ("verdict", "ParsedCodeBlock", lambda parsed: f"code block at line {parsed.block.line}"),
)


def _not_read(sent: object, why: str) -> EngineFault:
    return EngineFault("element-not-read", f"{why}: {str(sent)[:200]}")


def _document(sent: Mapping[str, Any], corpus: Corpus | None) -> dict[str, Any]:
    """A document as its record reads it, whole: the engine names it by its path, and what it read of it, its text, sections, tables
    and code blocks, is asked of the engine by the corpus's ticket, once for a corpus, which is what it was when it was made. Only a
    rule with a function that is handed a document asks: one without reads none of this."""
    path = sent["$document"]
    held = None if corpus is None else corpus._documents.get(path)
    if corpus is None or held is None:
        raise _not_read(sent, "the engine named a document that the rule's corpus does not hold")
    whole = corpus._read.get(path)
    if whole is None:
        file, frozen, index = held
        text, model = (asked(HOOK.engine.judge, _request("read", ticket=corpus._ticket, doc=index, part=part), "a document") for part in ("text", "model"))
        if text.get("ok") is not True or model.get("ok") is not True or not isinstance(text.get("value"), str) or not isinstance(model.get("value"), dict):
            raise _not_read(sent, f"the engine did not answer what it read of the document: {text.get('reason', model.get('reason'))}")
        whole = corpus._read[path] = {"relPath": path, "file": file, "frozen": frozen, "text": text["value"], **model["value"]}
    if ("file" in sent and sent["file"] != whole["file"]) or ("frozen" in sent and sent["frozen"] != whole["frozen"]):
        raise _not_read(sent, "the engine named a document otherwise than the rule's corpus lists it")
    return whole


def _placed(sent: Any, corpus: Corpus | None) -> Any:
    """What the engine sent of an element, each document it names (`doc`, a link's target) as its record reads one."""
    if isinstance(sent, dict):
        return _document(sent, corpus) if "$document" in sent else {key: _placed(value, corpus) for key, value in sent.items()}
    return [_placed(each, corpus) for each in sent] if isinstance(sent, list) else sent


def _element(sent: Any, corpus: Corpus | None) -> Element:
    """An element the engine asks a function about, as its record. A field of a record that the engine did not send is a fault,
    never a value: so is an element that is none of eess-md's."""
    if isinstance(sent, str):
        sent = {"$document": sent}
    if not isinstance(sent, dict):
        raise _not_read(sent, "the engine sent what is no element")
    from eess_md import _builder as records  # the generated records, which import this module: read when the first is made

    if "$unread" in sent:
        # One the engine could not read whole, as far as it is known: whatever the engine sent of it, which is its record's fields
        # or a fault (where it stands; a mention's text and groups; a link's block and sections). A function that reads no more is
        # answered; a field nobody knows raises `Unread` where it is read, as TypeScript's view throws.
        part = records.MdLink if sent["$unread"] == "link" else records.MdMention
        known = {key: value for key, value in sent.items() if key not in ("$unread", "keepBackticks")}
        if part is records.MdMention and "keepBackticks" not in sent:
            # Which groups are code is said only of a rule that asks for it: of any other, no mention has them, read or not.
            known.setdefault("codeGroups", None)
        try:
            if not {"doc", "line"} <= known.keys():
                raise KeyError("where it stands")
            seen = part._seen(_placed(known, corpus))
        except (KeyError, TypeError) as lacking:
            raise _not_read(sent, f"the engine sent an element it could not read whole with or without {lacking}") from None
        return Element(seen, seen.doc.file, seen.line, str(known.get("text", f"{seen.doc.rel_path}:{seen.line}")))

    try:
        if "$document" in sent:
            document = records.MdDocument._of(_document(sent, corpus))
            return Element(document, document.file, 1, document.rel_path)
        kinds = [(kind, named) for member, kind, named in _RECORDS if member in sent]
        if len(kinds) != 1:
            raise _not_read(sent, "the engine sent an element that is none of eess-md's, or more than one")
        [(kind, named)] = kinds
        record = getattr(records, kind)._of(_placed(sent, corpus))
    except (KeyError, TypeError) as lacking:
        raise _not_read(sent, f"the engine sent an element without {lacking}") from None
    return Element(record, record.doc.file, record.line, named(record))


def _argument(sent: Any, corpus: Corpus | None, writing: Writing) -> object:
    """One argument of a plain function: an element as its record, a value of the author's own that the plan named, itself, and
    data as it is."""
    if not isinstance(sent, dict):
        return sent
    if "$host" in sent:
        number = sent["$host"]
        if type(number) is not int or not 0 <= number < len(writing.values):
            raise _not_read(sent, "the engine named a value that the rule does not hold")
        return writing.values[number]
    return _element(sent, corpus).record if "$document" in sent or "doc" in sent else sent


def _request(op: str, **members: object) -> dict[str, Any]:
    return {"version": "eess-plan/1", "dialect": "eess-md", "op": op, "cwd": os.getcwd(), **members}


def _judging(kind: str, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
    corpora = writing.corpora() if isinstance(writing, _Naming) else {}
    return _request("judge", cwd=writing.here, kind=kind, plan=dict(plan), corpora=corpora, host=WRITTEN)


def _written(plan: Mapping[str, Any]) -> str:
    """The last step of `plan`, as Python writes its name."""
    name = str(plan["chain"][-1]["name"])
    return SPELLING.get(name, name)


def _loaded(call: Mapping[str, Any], folder: str | None) -> tuple[int, str, dict[str, tuple[str, bool, int]]]:
    """The corpus a call of `corpus()`, read from `folder`, or of `corpus_from_text()` says, held by the engine: its ticket, the
    key of what was read, and each document by its path, with its file, whether it is frozen and its place in the corpus. What it refuses of one is raised
    in its words."""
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
    listed = said.get("documents")
    if not isinstance(ticket, int) or not isinstance(key, str) or not isinstance(at, str) or not isinstance(listed, list):
        raise EngineFault("load", str(said)[:400])
    documents = {str(path): (f"{at.rstrip('/')}/{path}", frozen is True, index) for index, (path, frozen) in enumerate(listed)}
    try:
        if text:
            _registered(name, at, args[0], root is not None)
    except BaseException:
        _LEFT.append(ticket)
        raise
    return ticket, key, documents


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
