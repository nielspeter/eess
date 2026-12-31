"""How eess asks its engine (ADR-027 clauses 2 and 6; plan 0686, task 82): what an answer is, read once for every dialect, so that
nothing an answer lacks is taken for a pass; the one handle of the process that ends every rule and the run of `eess check`; and the
texts a rule judges that are no files. The dialects read what they need of it from `eess.internal`. Standard library and
`eess_binding` only."""

from __future__ import annotations

import json
import os
from collections.abc import Callable, Iterator, Mapping, Sequence
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

import eess_binding

from eess._refusals import ArchConfigError, EngineFault, Refused, refusing

if TYPE_CHECKING:
    from eess._runtime import Writing

__all__ = ["KERNEL", "Asker", "asked", "finished", "judged", "kernel", "register_source_text", "reported", "reporter", "reset"]

__tracebackhide__ = refusing

#: One of `eess_binding`'s doors: an engine's `judge`, or the function that asks a fresh one.
Door = Callable[[str], str]

#: What a refusal names: a text, or what finds it where there is one to name.
Subject = str | Callable[[], str]

#: The engine every rule of every dialect ends on, and the run after them. What a run counts, a waiver used or a notice said, is
#: kept by the handle that said it, so there is one. It is only ever asked with a request's own data and never with a function to
#: call (`judge_with`), so it stays one handle, whichever thread asks. Made as this is imported, for two threads that each made
#: one would each count their own.
_REPORTER = eess_binding.Engine()

#: The reasons an engine's refusal may open with, where it says why in one text: what a function of the author's answered that is of
#: another kind than its place takes, and a source file that cannot be read.
_NAMED = ("value-not-data", "source-file-not-read")

#: The texts registered (`register_source_text`), by their root.
_TEXTS: dict[str, dict[str, str]] = {}


@dataclass(frozen=True, slots=True)
class Asker:
    """A dialect's engine as a host asks it: the one writer of a request (`eess-plan/1`). `answers` is the form of that dialect's
    answers the host reads (`native/conformance/SCHEMA.md`, "The form a host reads"; ADR-025 clause 3): each host says it once, in
    its `Asker`, and raises it when it reads what an engine began to send and an older host would misread."""

    dialect: str
    answers: int

    def request(self, op: str, **members: object) -> dict[str, Any]:
        """A request of `op`, from the folder the process stands in where `members` names no other (`cwd`)."""
        here = members["cwd"] if "cwd" in members else os.getcwd()
        return {"version": "eess-plan/1", "dialect": self.dialect, "answers": self.answers, "op": op, "cwd": here, **members}


#: The kernel's engine, as this package reads its answers. A dialect that asks it reads them by its own code, and says so by an
#: `Asker` of its own.
KERNEL = Asker("eess", answers=1)


def asked(ask: Door, request: Mapping[str, Any], subject: Subject) -> dict[str, Any]:
    """What the engine answered `request`. A refusal and a fault are raised, each by its name, and so is an answer that is
    neither of them nor what was asked for."""
    __tracebackhide__ = True
    answer = eess_binding.answered(ask(json.dumps(request)))
    if "declined" in answer:
        raise Refused(_named(subject), str(answer["declined"]), str(answer.get("detail", "")))
    if "fault" in answer:
        at = answer.get("at")
        raise EngineFault(str(answer["fault"]), str(answer.get("detail", "")), at if isinstance(at, str) else None)
    said = json.loads(answer["stdout"]) if isinstance(answer.get("stdout"), str) else None
    if not isinstance(said, dict):
        raise EngineFault("no-answer", f"`{request['op']}` was asked, and the answer says nothing: {answer}")
    return said


def judged(ask: Door, request: Mapping[str, Any], subject: Subject) -> dict[str, Any]:
    """What a dialect's engine said of the rule or the preset it was asked to judge. One it does not judge is refused, and one it
    takes for misconfigured is an `ArchConfigError`, each in the engine's words."""
    __tracebackhide__ = True
    said = asked(ask, request, subject)
    if said.get("judged") is not True:
        detail = str(said.get("reason", said.get("threw", "the engine judged nothing")))
        # An answer that says why in one text opens with its reason where it has one of its own, as TypeScript's host reads it.
        named = next((reason for reason in _NAMED if detail.startswith(f"{reason}: ")), None)
        if named is not None:
            raise Refused(_named(subject), named, detail[len(named) + 2:])
        raise Refused(_named(subject), "rule-kind-not-ported", detail)
    if said.get("refused") is not None:
        raise ArchConfigError(str(said["refused"]), reason="rule-misconfigured", subject=_named(subject))
    return said


def _named(subject: Subject) -> str:
    return subject if isinstance(subject, str) else subject()


def kernel(function: str, *args: object) -> Any:
    """What the kernel's `function` answers of `args`. Anything but its answer (a binding without the function, a fault) is
    raised: a check that could not be made is not one that passed."""
    __tracebackhide__ = True
    said = asked(eess_binding.judge, KERNEL.request("call", function=function, args=list(args)), function)
    if "value" not in said:
        raise EngineFault(function, str(said))
    return said["value"]


# ---- the end of a rule --------------------------------------------------------------------------------------------------------------


def reporter() -> eess_binding.Engine:
    """The engine that ends every rule, and the run of `eess check` over them."""
    return _REPORTER


def reset() -> None:
    """Forgets what was counted before: asked as a run starts, before its rule files are loaded, for a rule one of them judges
    as it loads is the run's."""
    for part in ("comment-suppression", "diff-disclosure", "edge-coverage"):
        asked(_REPORTER.judge, KERNEL.request("state", reset=part), "eess check")


def reported(terminal: str, said: Mapping[str, Any], writing: Writing, **members: object) -> dict[str, Any]:
    """What the kernel's `terminal` says of a rule a dialect's engine judged: its exclusions and its comments applied, its report
    written, its verdict. `said` is that engine's answer, whose receipt and whose rule go on as they came: read by one reader,
    the rule cannot lose an exclusion between two, nor the receipt what the rule examined, without which nothing found is a pass.
    The files that hold a waiver of the rule (`waiverFiles`) are named as the findings' are, for the kernel reads both alike.
    `writing` wrote the rule's plan, and says its files as their author does; `members` are the request's others (the report's
    format, who writes the rules)."""
    __tracebackhide__ = True
    found, rule = _found(said, writing), said.get("rule")
    if not isinstance(rule, Mapping):
        raise EngineFault("no-verdict", "the rule was judged, and the answer says neither its id nor what it excludes")
    subject = str(rule.get("id") or rule.get("describe") or "(no id)")
    # A path, or `{"file", "examined": false}` where the rule examined nothing of the file.
    held = [{"file": file} if isinstance(file, str) else file for file in rule.get("waiverFiles") or ()]
    files = [{**each, "file": writing.file(each["file"])} for each in held]
    named = {**rule, "waiverFiles": [each if "examined" in each else each["file"] for each in files]} if "waiverFiles" in rule else rule
    return _ended("terminal", said, found, writing, subject, terminal=terminal, rule=named, **_registry([*found, *files]), **members)


def finished(said: Mapping[str, Any], writing: Writing, subject: str, **members: object) -> dict[str, Any]:
    """What the kernel says of a preset a dialect's engine judged, its rules' findings one receipt (`finish-preset`). What comments
    waived of them was taken away where they were judged, and is counted here with every rule's. `writing` wrote its plan, and
    `members` are the preset's options of its report, and who writes the rules."""
    __tracebackhide__ = True
    found = _found(said, writing)
    if said.get("suppressions"):
        asked(_REPORTER.judge, KERNEL.request("state", record=said["suppressions"]), subject)
    return _ended("finish-preset", said, found, writing, subject, **members)


def _found(said: Mapping[str, Any], writing: Writing) -> list[dict[str, Any]]:
    """The findings of the receipt a dialect's engine answered, where it says as well how many elements were examined, each file as
    the rule's author names it."""
    receipt = said.get("receipt")
    found, evidence = (receipt.get("violations"), receipt.get("evidence")) if isinstance(receipt, Mapping) else (None, None)
    if not isinstance(found, list) or not isinstance(evidence, Mapping) or type(evidence.get("examined")) is not int:
        raise EngineFault("no-verdict", "the rule was judged, and the answer says not both what was found and how many elements were examined")
    return [{**one, "file": writing.file(one["file"])} if isinstance(one.get("file"), str) else one for one in found]


def _ended(op: str, said: Mapping[str, Any], found: Sequence[Mapping[str, Any]], writing: Writing, subject: str, **members: object) -> dict[str, Any]:
    """What the kernel's `op` says over the receipt of `said`, its findings `found`, on the engine that reports, each finding it names
    by its place put back. It reads a file for its waivers, and shows it, from the folder its name was said from."""
    __tracebackhide__ = True
    try:
        answer = asked(_REPORTER.judge, KERNEL.request(op, cwd=writing.here, receipt={**said["receipt"], "violations": found},
                                                       env=eess_binding.environment(), **members), subject)
    except EngineFault as fault:
        # The handle has a new engine for its next request (bug 0886), and what the run counted was the old one's (`reset()` names it).
        raise EngineFault(fault.fault, f"{fault.detail}: this rule was not reported. The rules after it are, "
                                       "and the run's counts start again at none: what comments waived, what a diff hid, "
                                       "and the allowlists that nothing tested", fault.at) from None
    ends = {end: answer.get(end) for end in ("result", "threw")}
    return {**answer, **{end: {**one, "violations": [*_placed(one["violations"], found)]}
                         for end, one in ends.items() if isinstance(one, Mapping) and isinstance(one.get("violations"), list)}}


def _placed(said: Sequence[Any], found: Sequence[Mapping[str, Any]]) -> Iterator[dict[str, Any]]:
    """The findings the kernel left. It names those of the receipt by their places, a run of them that it stamped alike as one
    (`{"at", "to", "set"}`), and writes its own whole (`{"violation"}`). What names no finding is a fault: one left out of what a
    rule's `violations()` returns would be missed by nobody."""
    for each in said:
        match each:
            case {"violation": Mapping() as made, **more} if not more:
                yield dict(made)
                continue
            case {"at": int(at), **more} if more.keys() <= {"to", "set"}:
                to, stamped = more.get("to", at + 1), more.get("set", {})
                if isinstance(to, int) and 0 <= at < to <= len(found) and isinstance(stamped, Mapping):
                    yield from ({**one, **stamped} for one in found[at:to])
                    continue
        raise EngineFault("no-verdict", f"the kernel names a finding by {json.dumps(each)}, which is none of the {len(found)} it was given")


# ---- texts that are no files --------------------------------------------------------------------------------------------------------


def register_source_text(root: str, texts: Mapping[str, str]) -> None:
    """Claims `root` for the files of a dialect's that are texts and not on disk (ADR-024): each file under it is the text `texts`
    has for its path, for every rule of this process, and the comments that waive one of its findings are read there and nowhere
    else. The kernel says what is no root to claim: one that is on disk, or that holds other texts already."""
    __tracebackhide__ = True
    own = dict(texts)
    held: dict[str, Any] = {"claimed": [*_TEXTS]}
    given = [root, [*map(list, own.items())]]
    said = kernel("registerSourceText", *given, held)
    if isinstance(said, dict) and isinstance(said.get("wants"), str):
        # Claimed already: these very texts, or others, which the kernel compares.
        there = _TEXTS[said["wants"]]
        said = kernel("registerSourceText", *given, {**held, "with": [said["wants"], [*map(list, there.items())]]})
    if isinstance(said, dict) and isinstance(said.get("error"), Mapping):
        raise ArchConfigError(str(said["error"].get("message")), reason="texts-not-registered", subject=root)
    if said is None:
        return
    if not isinstance(said, str):
        raise EngineFault("registerSourceText", str(said))
    if _TEXTS.setdefault(said, own) != own:
        register_source_text(root, own)  # another thread claimed it meanwhile, for other texts: the kernel says so


def _registry(found: Sequence[Mapping[str, Any]]) -> dict[str, Any]:
    """The registered texts, as a request says them. Each root is always there, for a finding under it whose text is not sent is
    one the kernel reports; and of the texts, those that `found` names, which are all that is read of them."""
    if not _TEXTS or not found:
        return {}
    roots = []
    for root, texts in [*_TEXTS.items()]:
        paths = sorted({file[len(root) + 1:] for file in (one.get("file") for one in found) if isinstance(file, str) and file.startswith(f"{root}/")})
        roots.append([root, [[path, texts[path]] for path in paths if path in texts]])
    return {"registry": {"roots": roots}}
