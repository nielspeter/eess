"""A predicate, a condition and a plain function that a rule's author wrote, over eess-md's elements (plan 0686, tasks 83 and 85): each
is handed a typed record of what the engine read, a rule fails by what it reads there, and whatever a function does that is no answer
refuses the rule by name. Through `violations()` and `check()`, on the engine as it is installed."""

from __future__ import annotations

import dataclasses
import json
import pathlib
import re
from collections.abc import Callable, Iterator
from typing import Any, get_type_hints

import eess_binding
import pytest

import eess.internal
import eess_md
from eess_md import (
    ArchConfigError,
    ArchRuleError,
    CannotJudge,
    Corpus,
    Finding,
    MdDocument,
    MdLink,
    MdMention,
    MdRow,
    MdSectionElement,
    MdTaskItem,
    MdTerm,
    Refused,
    Rule,
    _runtime,
    corpus,
    corpus_from_text,
    define_condition,
    define_predicate,
    docs,
    each,
    have_table_rows_satisfying,
    in_documents,
    links,
    mentions,
    not_,
    pattern,
    pointers,
    rows,
    sections,
    task_items,
    terms,
)

A = """# A

See [bug 1](b.md#b), [x][ref] and <a href="b.md">h</a>.

[ref]: b.md

- [ ] open
- [x] done

| k | v |
|---|---|
| x | y |

## Deep

State: Done
"""
TEXTS = {"docs/a.md": A, "docs/b.md": "# B\n"}


@pytest.fixture
def c() -> Corpus:
    return corpus_from_text(TEXTS)


def found(rule: Rule) -> list[tuple[str, str, int, str]]:
    return [(each.element, each.file.rpartition("/docs/")[2], each.line, each.message) for each in rule.violations()]


# ---- each element, typed: a function reads its fields, and a rule fails by them -----------------------------------------------------


def test_a_predicate_reads_a_links_document_and_a_condition_fails_by_its_fields(c: Corpus) -> None:
    def in_a(link: MdLink) -> bool:
        return link.doc.rel_path == "docs/a.md" and not link.external

    def by_reference(link: MdLink) -> bool:
        return link.definition is not None

    rule = links(c).that().satisfy(define_predicate("are in a", in_a)).should().satisfy(
        define_condition("be written by reference", each(by_reference, "is written inline")))
    assert found(rule) == [("b.md#b", "a.md", 3, "is written inline"), ("b.md", "a.md", 3, "is written inline")]
    with pytest.raises(ArchRuleError, match="is written inline"):
        rule.check()


def element_rules(c: Corpus) -> Iterator[tuple[type, Callable[[Callable[[Any], bool]], Rule], Callable[[Any], bool], list[tuple[str, int]]]]:
    """Of each kind: its record, a rule over it with a condition of the author's, a function that reads a field, and what fails by it."""
    yield MdDocument, lambda test: docs(c).should().satisfy(define_condition("be b", each(test, "no"))), lambda d: d.rel_path == "docs/b.md" and not d.frozen and d.text.startswith("# B"), [("docs/a.md", 1)]
    yield MdLink, lambda test: links(c).should().satisfy(define_condition("c", each(test, "no"))), lambda link: link.text == "h", [("b.md#b", 3), ("b.md", 3)]
    yield (MdMention, lambda test: mentions(c, pattern=pattern(r"bug \d+|done")).should().satisfy(define_condition("c", each(test, "no"))),
           lambda m: m.link is not None and m.link.target.kind == "document", [("done", 8)])
    yield MdRow, lambda test: rows(c, columns={"k": pattern("k")}).should().satisfy(define_condition("c", each(test, "no"))), lambda row: row.cells[row.table.header.index("v")] == "z", [("row 1", 12)]
    yield MdSectionElement, lambda test: sections(c).should().satisfy(define_condition("c", each(test, "no"))), lambda s: s.depth == 1 and s.section_path == (), [("Deep", 14)]
    yield MdTaskItem, lambda test: task_items(c).should().satisfy(define_condition("c", each(test, "no"))), lambda box: box.checked and box.state == "done", [("open", 7)]


def test_a_function_reads_a_field_of_each_kind_of_element_and_a_rule_fails_by_it(c: Corpus) -> None:
    for record, write, test, fails in element_rules(c):
        handed: list[object] = []

        def reads(element: Any, test: Callable[[Any], bool] = test, handed: list[object] = handed) -> bool:
            handed.append(element)
            return test(element)

        assert [(element, line) for element, _, line, _ in found(write(reads))] == fails, record
        assert handed and all(type(each) is record for each in handed), record
        # Frozen: what a function is handed is what the file writes, and no function changes it for the next.
        with pytest.raises(dataclasses.FrozenInstanceError):
            setattr(handed[0], dataclasses.fields(handed[0])[0].name, None)  # type: ignore[arg-type]


def test_a_term_is_filtered_by_a_predicate_and_keyed_by_a_function(c: Corpus) -> None:
    seen: list[MdTerm] = []

    def done(term: MdTerm) -> bool:
        seen.append(term)
        return term.label == "State" and term.form == "pattern"

    rule = terms(c, label=pattern("State")).that().satisfy(define_predicate("are states", done)).should().be_unique_by(lambda term: term.doc.rel_path, "document")
    assert (rule.violations().examined, found(rule), [type(each) for each in seen[:1]]) == (1, [], [MdTerm])


# ---- the description says what the engine sends -----------------------------------------------------------------------------------


def described() -> dict[str, dict[str, bool]]:
    """Each record of eess-md's description: the fields Python has, and whether each may be left out."""
    api = json.loads((pathlib.Path(__file__).parents[4] / "native/api/eess-md.json").read_text(encoding="utf-8"))
    return {e["name"]: {f["name"]: f.get("optional", False) for f in e["fields"] if "host" not in f} for e in api["elements"]}


#: Every record of the description, by the member of what holds it; a document's own are read with it, and a mention's link holds the rest.
PARTS = {"MdLink": {"block": "MdLinkBlock", "definition": "MdLinkDefinition"}, "MdMention": {"link": "MdMentionLink", "span": "MdMentionSpan"},
         "MdRow": {"table": "MdTable"}, "MdMentionLink": {"target": "LinkTarget"}, "LinkTarget": {"fragment": "FragmentVerdict"},
         "FragmentVerdict": {"uncounted": "FragmentVerdictUncounted", "column": "FragmentVerdictColumn"},
         "MdDocument": {"sections": "MdSection", "tables": "MdTable", "codeBlocks": "MdCodeBlock"}}
KINDS = {"url": "MdLink", "groups": "MdMention", "cells": "MdRow", "depth": "MdSectionElement", "mark": "MdTaskItem", "form": "MdTerm", "startLine": "MdPointer"}
#: The two that no engine hands a function: a function over parsed code blocks is refused, from every host.
NEVER_SENT = {"ParsedCodeBlock", "ParsedCodeBlockVerdict"}

EVERY_TARGET = """# A

m1 [m1](b.md#nope) m2 [m2](b.md#s) m3 [m3](b.md#n) m5 [m5](../src/a.py#L1C99) m7 [m7](gone.md) m9 [m9](../src#x) m10 [m10](https://x.y/) m11 [m11](#a)

See `src/a.py:1` and src/a.py:1-2.

| k | v |
|---|---|
| x | y |

```py
x = 1
```
"""


def test_every_field_the_description_says_is_sent_and_nothing_is_sent_that_it_does_not_say(
        c: Corpus, tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    # `check:api` names this test as what holds eess-md's description of its elements to its engine (`HELD_BY`, scripts/check-api.mjs),
    # and refuses a record of the description that this file does not name. Each record is asked of the engine here, or is in
    # `NEVER_SENT` with the refusal that says so.
    sent: list[Any] = []
    judge_with = eess_binding.Engine.judge_with

    def listening(self: eess_binding.Engine, request: str, host: Callable[[str], str]) -> str:
        def heard(call: str) -> str:
            sent.extend(json.loads(call).get("elements", []))
            return host(call)

        return judge_with(self, request, heard)

    monkeypatch.setattr(eess_binding.Engine, "judge_with", listening)
    for _, write, _, _ in element_rules(c):
        write(lambda element: True).violations()
    every: eess_md.Predicate[Any] = define_predicate("are any", lambda element: True)
    terms(c, label=pattern("State")).that().satisfy(every).should().be_unique_by(lambda term: term.value, "value").violations()
    write_files(tmp_path, {"docs/a.md": EVERY_TARGET, "docs/b.md": '# B\n\n<span id="s">s</span> <a name="n">n</a>\n', "src/a.py": "x = 1\n"})
    monkeypatch.chdir(tmp_path)
    on_disk = corpus(roots=["docs/**"])
    assert pointers(on_disk).that().satisfy(every).should().resolve().violations().examined == 2
    mentions(on_disk, pattern=pattern(r"m\d+")).that().satisfy(every).should().be_linked().violations()
    fields, seen = described(), set[str]()

    def held(name: str, view: dict[str, Any]) -> None:
        """One record as the engine sent it, and each record it holds, against the description's fields of it."""
        seen.add(name)
        # `get` is a function in TypeScript, sent as what it answers for each role: no field of Python's record.
        only_typescript = {f for f in view if f.startswith("$")} | ({"get"} if name == "MdRow" else set())
        assert set(view) - only_typescript <= set(fields[name]), (name, view)
        assert {f for f, optional in fields[name].items() if not optional} <= set(view), (name, view)
        for member, part in PARTS.get(name, {}).items():
            for one in view[member] if isinstance(view.get(member), list) else [view.get(member)]:
                if isinstance(one, dict):
                    held(part, one)

    for view in sent:
        if not isinstance(view, str):
            [name] = [kind for member, kind in KINDS.items() if member in view]
            held(name, view)
            assert set(view["doc"]) == {"$document", "file", "frozen"}
    # A document is named by its path, and what the engine read of it is asked by the corpus's ticket: every field but the three it
    # is listed with (`corpus()`'s own answer).
    for index in range(2):
        read = {part: eess.internal.asked(_runtime.HOOK.engine.judge, _runtime._request("read", ticket=on_disk._ticket, doc=index, part=part), "a document")
                for part in ("text", "model")}
        assert isinstance(read["text"]["value"], str)
        held("MdDocument", {"file": "", "relPath": "", "frozen": False, "text": read["text"]["value"], **read["model"]["value"]})
    assert seen == set(fields) - NEVER_SENT and NEVER_SENT <= set(fields)
    # And each record's fields are the description's, by Python's names.
    for name, said in fields.items():
        assert len(dataclasses.fields(getattr(eess_md, name))) == len(said) == len(get_type_hints(getattr(eess_md, name))), name


def test_no_engine_hands_a_function_a_parsed_code_block(c: Corpus) -> None:
    # So `ParsedCodeBlock` and its verdict are records nothing is held to (`NEVER_SENT`): the day the engine calls a function over
    # code blocks, this is red, and the two are asked of it above. The blocks are given as TypeScript's host gives them.
    writing = _runtime.HOOK.writing()
    assert isinstance(writing, _runtime._Naming)
    parsed = {"corpus": writing.corpus(c), "language": "py", "parser": {"name": "p", "version": "1"}, "failure": None,
              "blocks": [{"doc": "docs/a.md", "line": 1, "value": "x", "verdict": {"outcome": "valid"}}]}
    for steps in ([("should", []), ("satisfy", [{"host": 0, "as": "condition", "description": "x"}])],
                  [("that", []), ("satisfy", [{"host": 0, "as": "predicate", "description": "x"}]), ("should", []), ("parse", [])]):
        chain = [{"name": "codeBlocks", "from": "@nielspeter/eess-md", "args": [{"parsed": parsed}]}, *({"name": name, "args": args} for name, args in steps)]
        called: list[str] = []

        def host(call: str, called: list[str] = called) -> str:
            called.append(call)
            return "{}"

        said = eess.internal.asked(lambda text: _runtime.HOOK.engine.judge_with(text, host), _runtime._judging("rule", {"chain": chain}, writing), "code blocks")
        assert said.get("judged") is False and "not built natively" in str(said.get("reason")) and not called, said


def write_files(folder: pathlib.Path, files: dict[str, str]) -> None:
    for name, text in files.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")


# ---- a document, whole -------------------------------------------------------------------------------------------------------------


def test_a_function_reads_a_documents_text_sections_tables_and_code_blocks(c: Corpus) -> None:
    # Bug 1015: a document was its path and nothing of what it writes.
    def judged(document: MdDocument) -> bool:
        assert document.text == TEXTS[document.rel_path]
        return (len(document.text) > 10 and [s.name for s in document.sections if s.depth == 2] == ["Deep"] and document.tables[0].header == ("k", "v")
                and document.tables[0].rows == (("x", "y"),) and document.code_blocks == ())

    rule = docs(c).should().satisfy(define_condition("be whole", each(judged, "lacks a part")))
    assert found(rule) == [("docs/b.md", "b.md", 1, "lacks a part")]
    fenced = corpus_from_text({"a.md": "# A\n\n```py\nx = 1\n```\n\n```\nbare\n```\n"})
    blocks: list[Any] = []

    def has_code(document: MdDocument) -> bool:
        blocks.extend(document.code_blocks)
        return True

    docs(fenced).that().satisfy(define_predicate("have code", has_code)).should().have_title().check()
    assert [(b.lang, b.value, b.line) for b in blocks] == [("py", "x = 1", 3), (None, "bare", 7)]
    # The document of any other element is the same record, whole.
    texts: set[str] = set()

    def read(link: MdLink) -> bool:
        texts.add(link.doc.text)
        return True

    links(c).that().satisfy(define_predicate("are read", read)).should().resolve().violations()
    assert texts == {A}


def test_a_rule_without_a_function_reads_no_document_and_one_with_reads_each_once(c: Corpus, monkeypatch: pytest.MonkeyPatch) -> None:
    asked_for: list[tuple[str, Any]] = []
    judge = eess_binding.Engine.judge

    def listening(self: eess_binding.Engine, request: str) -> str:
        said = json.loads(request)
        if said.get("op") == "read":
            asked_for.append((said["part"], said["doc"]))
        return judge(self, request)

    monkeypatch.setattr(eess_binding.Engine, "judge", listening)
    docs(c).should().have_title().check()
    links(c).should().resolve().violations()
    assert asked_for == []
    kept = docs(c).that().satisfy(define_predicate("are any", lambda d: True)).should().have_title()
    kept.check()
    kept.check()
    links(c).that().satisfy(define_predicate("are any", lambda link: True)).should().resolve().violations()
    assert sorted(asked_for) == [("model", 0), ("model", 1), ("text", 0), ("text", 1)]


def test_a_list_of_records_that_is_not_there_is_none_and_no_error() -> None:
    # `MdLink.block_path` is the first list of records that may be left out: its reader makes a tuple of each, and of none, `None`.
    sent = {"doc": {"file": "/r/a.md", "relPath": "a.md", "frozen": False, "text": "", "sections": [], "tables": [], "codeBlocks": []}, "url": "b.md", "text": "b", "line": 3, "external": False}
    assert (MdLink._of(sent).block_path, MdLink._of({**sent, "blockPath": None}).block_path) == (None, None)
    path = MdLink._of({**sent, "blockPath": [{"line": 3, "text": "See"}], "sectionPath": ["A"]})
    assert (path.block_path, path.section_path) == ((eess_md.MdLinkBlock(line=3, text="See"),), ("A",))
    # A field that is not optional and was not sent is an error, never a value.
    with pytest.raises(KeyError, match="url"):
        MdLink._of({key: value for key, value in sent.items() if key != "url"})


# ---- an element eess-md could not read whole ---------------------------------------------------------------------------------------

UNREAD = {"notes/a.md": "# A\n\n<div>\nplan 0001\n</div>\n", "guide/b.md": "# B\n\n[plan 0002](../notes/a.md)\n"}


def test_a_mention_that_is_not_read_whole_is_asked_about_by_what_is_known_of_it() -> None:
    """The review of pull request 453, B1. A mention inside a block of raw HTML is known by its document, line, text and groups, and
    no more. What TypeScript answers for the same rules over these texts stands beside each (`b1_unread_mention.mjs` of that review,
    and its paired cases): Python failed the first, whatever the function said, and no exclusion cleared it."""
    c = corpus_from_text(UNREAD)
    asked: list[str] = []

    def in_the_guide(mention: MdMention) -> bool:
        asked.append(mention.text)
        return mention.doc.rel_path.startswith("guide/")

    def numbered(mention: MdMention) -> bool:
        return mention.groups == {} and mention.line > 0 and mention.text.startswith("plan")

    def in_code(mention: MdMention) -> bool:
        return mention.in_code

    every = mentions(c, pattern=pattern(r"plan \d+"))
    rule = every.that().satisfy(define_predicate("are in the guide", in_the_guide)).should().be_linked()
    # TypeScript: no finding, examined 1, `check()` and `warn()` pass, the function asked of both mentions.
    assert (found(rule), rule.violations().examined) == ([], 1)
    rule.check()
    rule.warn()
    assert sorted(set(asked)) == ["plan 0001", "plan 0002"]
    # A function that reads only what is known is answered of it. TypeScript: the unread mention is selected, and reported as one
    # that could not be read (`md/unread-mention`), which nothing waives.
    known = every.that().satisfy(define_predicate("are numbered", numbered)).should().be_linked()
    assert [(one.rule_id, pathlib.Path(one.file).name, one.line) for one in known.violations()] == [("md/unread-mention", "a.md", 4)]
    # A function that reads what nobody knows has no answer for that mention, and the engine reports it, as TypeScript's does.
    unknown = every.that().satisfy(define_predicate("are in code", in_code)).should().be_linked()
    assert [(one.rule_id, pathlib.Path(one.file).name, one.line) for one in unknown.violations()] == [("md/unread-mention", "a.md", 4)]
    with pytest.raises(ArchRuleError, match="plan 0001"):
        unknown.excluding(pattern(".")).check()


def test_a_plain_function_over_a_mention_that_is_not_read_whole_is_judged(monkeypatch: pytest.MonkeyPatch) -> None:
    # The same review, S1: `Unread` came out of `are_self_mentions()` as a fault of the rule file, with no words. What TypeScript
    # answers for the two rules over these texts (`self_mentions.mjs` of that review): no mention names its own document, so the
    # first examines nothing and says so; the second selects both, of which one is a link and the other is unread. The third rule's
    # answer is TypeScript's too, run by hand.
    c = corpus_from_text(UNREAD)

    def own() -> eess_md.Predicate[MdMention]:
        return eess_md.are_self_mentions(mention=lambda mention: mention.text, document=lambda document: document.rel_path)

    every = mentions(c, pattern=pattern(r"plan \d+"))
    none = every.that().satisfy(own()).should().be_linked().violations()
    assert (none.examined, [(one.rule_id, one.line, one.message[:31]) for one in none]) == (0, [(None, 0, "this rule examined zero units. ")])
    others = every.that().satisfy(not_(own())).should().be_linked().violations()
    assert (others.examined, [(one.rule_id, pathlib.Path(one.file).name, one.line) for one in others]) == (1, [("md/unread-mention", "a.md", 4)])
    # A function that reads what nobody knows of the mention has no value for it, which the engine is told.
    link_of = eess_md.are_self_mentions(mention=lambda mention: str(mention.link), document=lambda document: document.rel_path)
    assert [one.rule_id for one in every.that().satisfy(not_(link_of)).should().be_linked().violations()] == ["md/unread-mention"]
    # What the engine sends of one: where it stands, its text and its groups, and nothing a record does not have.
    sent: list[Any] = []
    judge_with = eess_binding.Engine.judge_with

    def listening(self: eess_binding.Engine, request: str, host: Callable[[str], str]) -> str:
        def heard(call: str) -> str:
            sent.extend(view for view in json.loads(call).get("elements", []) if isinstance(view, dict) and "$unread" in view)
            return host(call)

        return judge_with(self, request, heard)

    monkeypatch.setattr(eess_binding.Engine, "judge_with", listening)
    mentions(c, pattern=pattern(r"plan \d+")).that().satisfy(define_predicate("are any", lambda mention: True)).should().be_linked().violations()
    assert sent and all(set(view) == {"$unread", "doc", "line", "text", "groups"} for view in sent)
    assert {"doc", "line", "text", "groups"} <= set(described()["MdMention"]) and {"doc", "line"} <= set(described()["MdLink"])


#: An attribute without quotes that holds a slash: a link in HTML that eess-md cannot read whole.
UNREAD_LINK = {"notes/a.md": "# A\n\nsee <a href=./b.md title=a/b>x</a>\n", "guide/b.md": "# B\n\n[ok](../notes/a.md)\n"}


def test_a_link_that_is_not_read_whole_is_asked_about_by_what_is_known_of_it(monkeypatch: pytest.MonkeyPatch) -> None:
    """The second review of pull request 453, B1: every `links()` rule with a function faulted over such a link (`element-not-read`),
    for what is known of a link is other than of a mention. Each rule here with what TypeScript answers for it over these texts
    (the review's rows `links_*`, `swallow-typescript.out`): `examined`, and the findings by their rule."""
    c = corpus_from_text(UNREAD_LINK)

    def url_false(link: MdLink) -> bool:
        try:
            return link.url != ""
        except BaseException:  # noqa: BLE001 - as the review's function, which swallows what it cannot read
            return False

    def url(link: MdLink) -> bool:
        return link.url != ""

    def where(link: MdLink) -> bool:
        return link.doc.rel_path.startswith("guide/")

    def where_notes(link: MdLink) -> bool:
        return link.doc.rel_path.startswith("notes/") and link.line > 0

    def block(link: MdLink) -> bool:
        return link.block is None or link.section_path is None or link.block_path is None

    def judged(test: Callable[[MdLink], bool], negated: bool = False) -> tuple[int, list[str | None]]:
        asked = define_predicate(test.__name__, test)
        said = links(c).that().satisfy(not_(asked) if negated else asked).should().resolve().violations()
        return said.examined, [one.rule_id for one in said]

    assert judged(url_false) == (1, [])
    assert judged(url) == (1, ["md/unread-link"])
    assert judged(where) == (1, [])
    assert judged(where_notes) == (0, ["md/unread-link"])
    assert judged(block) == (0, [None])  # nothing selected, said as zero units
    assert judged(url_false, negated=True) == judged(where, negated=True) == (0, ["md/unread-link"])
    links(c).that().satisfy(define_predicate("are in the guide", where)).should().resolve().check()
    # What the engine sends of one is its record's fields, whichever of them: nothing is listed here a second time.
    sent: list[Any] = []
    judge_with = eess_binding.Engine.judge_with

    def listening(self: eess_binding.Engine, request: str, host: Callable[[str], str]) -> str:
        def heard(call: str) -> str:
            sent.extend(view for view in json.loads(call).get("elements", []) if isinstance(view, dict) and "$unread" in view)
            return host(call)

        return judge_with(self, request, heard)

    monkeypatch.setattr(eess_binding.Engine, "judge_with", listening)
    judged(where)
    assert sent and all(view["$unread"] == "link" and {"doc", "line"} <= set(view) and set(view) - {"$unread"} <= set(described()["MdLink"]) for view in sent)
    assert any("sectionPath" in view for view in sent)


def test_an_unread_from_any_element_but_the_one_asked_about_refuses_the_rule_and_never_leaves_one_out(c: Corpus) -> None:
    """The second review, B2 (its table, `kept_unread.py`): a function that raised `Unread` itself, or read an unknown field of a
    mention it kept from an earlier rule, had the element it was asked about leave the rule in silence: 4 of 5 documents examined,
    nothing said. Each is the function's fault, by name; the condition fails every element, so a rule that passed left one out."""
    kept: list[MdMention] = []

    def keeps(mention: MdMention) -> bool:
        kept.append(mention)
        return True

    mentions(corpus_from_text(UNREAD), pattern=pattern(r"plan \d+")).that().satisfy(define_predicate("are kept", keeps)).should().be_linked().violations()
    assert any("read in part" in repr(one) for one in kept)

    def raising(chosen: Callable[[Any], bool]) -> Callable[[Any], bool]:
        def test(element: Any) -> bool:
            if chosen(element):
                raise eess.internal.Unread("x")
            return True

        return test

    def by_a_kept_one(chosen: Callable[[Any], bool]) -> Callable[[Any], bool]:
        unread = next(one for one in kept if "read in part" in repr(one))
        return lambda element: (not unread.in_code) if chosen(element) else True

    fails: eess_md.Condition[Any] = define_condition("fail", each(lambda element: False, "fails"))
    for how in (raising, by_a_kept_one):
        rules: list[Rule] = [
            docs(c).that().satisfy(define_predicate("p", how(lambda d: d.rel_path == "docs/a.md"))).should().satisfy(fails),
            links(c).that().satisfy(define_predicate("p", how(lambda link: link.doc.rel_path == "docs/a.md"))).should().satisfy(fails),
            sections(c).that().satisfy(define_predicate("p", how(lambda section: section.name == "Deep"))).should().satisfy(fails),
            task_items(c).that().satisfy(define_predicate("p", how(lambda box: not box.checked))).should().satisfy(fails),
            links(c).that().satisfy(in_documents(define_predicate("p", how(lambda d: d.rel_path == "docs/a.md")))).should().satisfy(fails),
            docs(c).should().satisfy(define_condition("c", each(how(lambda d: d.rel_path == "docs/a.md"), "fails"))),
            docs(c).should().be_unique_by(how(lambda d: d.rel_path == "docs/a.md"), "key"),  # type: ignore[arg-type]
        ]
        for rule in rules:
            for judge in (rule.check, rule.warn, rule.violations):
                with pytest.raises(ArchConfigError, match="raised Unread.*so the rule judged nothing") as refused:
                    judge()
                assert refused.value.reason == "author-function-raised"


# ---- a function that answers nothing a rule can take -------------------------------------------------------------------------------


def cannot(element: object) -> bool:
    raise CannotJudge("its text is not read here")


def test_a_cannot_judge_is_a_finding_that_no_exclusion_waives_in_every_reading(c: Corpus) -> None:
    unknown = define_predicate("are known", cannot)
    for rule in (docs(c).that().satisfy(unknown).should().have_title(),
                 docs(c).that().satisfy(not_(unknown)).should().have_title(),
                 links(c).that().satisfy(unknown).should().resolve()):
        for waived in (rule, rule.excluding(pattern(".")), rule.excluding("its text is not read here")):
            with pytest.raises(ArchRuleError, match="its text is not read here"):
                waived.check()
    # Where a predicate's answer becomes a filter of another kind of element, there is no finding to make of it, and eess-md refuses.
    with pytest.raises(ArchConfigError, match="cannot judge a subject.*its text is not read here"):
        links(c).that().satisfy(in_documents(unknown)).should().resolve().check()


async def later(element: object) -> bool:
    return True


@pytest.mark.parametrize(("test", "reason", "says"), [
    (lambda d: d.root, "author-function-raised", "raised AttributeError: 'MdDocument' object has no attribute 'root'"),
    (lambda d: None, "author-function-answered-no-bool", "answered None"),
    (lambda d: 1, "author-function-answered-no-bool", "answered 1 \\(int\\)"),
    (lambda d: "yes", "author-function-answered-no-bool", "answered 'yes'"),
    (later, "author-function-answered-no-bool", "a coroutine"),
    (lambda d: pytest.skip("not today"), "author-function-raised", "raised Skipped"),
    (lambda d: exit(0), "author-function-raised", "raised SystemExit"),
])
def test_a_function_that_answers_no_bool_refuses_the_rule_and_never_passes(c: Corpus, test: Any, reason: str, says: str) -> None:
    for rule in (docs(c).that().satisfy(define_predicate("are fine", test)).should().have_title(),
                 docs(c).should().satisfy(define_condition("be fine", each(test, "is not"))),
                 links(c).that().satisfy(in_documents(define_predicate("are fine", test))).should().resolve()):
        for judge in (rule.check, rule.warn, rule.violations):
            with pytest.raises(ArchConfigError, match=f"{says}.*asked of `docs/a.md`.*so the rule judged nothing") as refused:
                judge()
            assert refused.value.reason == reason


def test_a_condition_over_the_whole_selection_answers_findings_or_refuses_the_rule(c: Corpus) -> None:
    def one_link_each(found: list[MdLink], context: eess_md.ConditionContext) -> list[Finding]:
        return [Finding(rule=context["rule"], element=link.url, file=link.doc.file, line=link.line, message=f"{len(found)} links in {link.doc.rel_path}")
                for link in found[1:]]

    rule = links(c).should().satisfy(define_condition("be alone", one_link_each))
    assert found(rule) == [("b.md", "a.md", 3, "3 links in docs/a.md"), ("b.md", "a.md", 3, "3 links in docs/a.md")]
    for wrong, says in ((lambda found, context: "none", "answered 'none'"), (lambda found, context: [found[0]], "answered \\[MdLink"),
                        (lambda found, context: found[9], "raised IndexError")):
        with pytest.raises(ArchConfigError, match=f"{says}.*so the rule judged nothing"):
            links(c).should().satisfy(define_condition("be alone", wrong)).check()  # type: ignore[arg-type]


def test_a_key_that_is_no_text_refuses_the_rule(c: Corpus) -> None:
    assert [element for element, *_ in found(docs(c).should().be_unique_by(lambda d: d.file[:1], "first letter"))] == ["docs/a.md", "docs/b.md"]
    assert found(docs(c).should().be_unique_by(lambda d: d.rel_path, "path")) == []
    for key, reason in ((lambda d: 5, "author-function-answered-no-data"), (lambda d: d.nope, "author-function-raised")):
        with pytest.raises(ArchConfigError, match="so the rule judged nothing") as refused:
            docs(c).should().be_unique_by(key, "key").check()  # type: ignore[arg-type]
        assert refused.value.reason == reason


# ---- the rows of a table, each handed to a function of the author's (bugs 1111 and 1112) --------------------------------------------

GRADES = {"item": pattern("^Item$"), "grade": pattern("^Grade$")}


def notes(count: int, rows_each: int) -> Corpus:
    """Notes that each hold a table of `rows_each` rows under "Grades": the row at 1 holds the grade 9, any other a grade from 1 to 5."""
    def text(number: int) -> str:
        body = "".join(f"| item {number}.{at} | {9 if at == 1 else 1 + at % 5} |\n" for at in range(rows_each))
        return f"# Note {number}\n\n## Grades\n\n| Item | Grade |\n| --- | --- |\n{body}"

    return corpus_from_text({f"notes/{number:03d}.md": text(number) for number in range(1, count + 1)})


def faults(row: MdRow) -> list[str]:
    """What a `row` written as documented answers: a text for a grade that is none of 1 to 5."""
    grade = row.cells[row.table.header.index("Grade")]
    return [] if grade in "12345" else [f"grade {grade}"]


def graded(count: int, rows_each: int, row: Callable[[MdRow], Any]) -> Rule:
    return docs(notes(count, rows_each)).should().satisfy(have_table_rows_satisfying(columns=GRADES, row=row, section="Grades"))


@pytest.mark.parametrize(("count", "rows_each", "faulty"), [(16, 1, 0), (17, 1, 0), (1, 16, 1), (1, 17, 1), (8, 2, 8), (9, 2, 9), (40, 10, 40)])
def test_a_row_function_is_asked_of_every_row_however_many_there_are(count: int, rows_each: int, faulty: int) -> None:
    asked: list[tuple[str, int]] = []

    def row(one: MdRow) -> list[str]:
        asked.append((one.doc.rel_path, one.row_index))
        return faults(one)

    judged = graded(count, rows_each, row).violations()
    assert judged.examined == count
    assert [each.message for each in judged] == ["grade 9"] * faulty
    # Each row once: the rounds a rule is read in do not grow with its rows.
    assert len(asked) == len(set(asked)) == count * rows_each


def test_a_finding_past_the_sixteenth_row_names_its_row() -> None:
    judged = graded(1, 20, lambda row: ["the nineteenth"] if row.row_index == 18 else []).violations()
    assert [(each.element, each.line, each.message) for each in judged] == [("notes/001.md (Grades row 19)", 5, "the nineteenth")]


@pytest.mark.parametrize(("answer", "shown"), [
    (False, "`False`"),
    (True, "`True`"),
    (None, "`None`"),
    ("the grade is wrong", 'the text "the grade is wrong"'),
    ("", 'the text ""'),
    ({"grade": "wrong"}, "a dict"),
    ([None], "a list that holds `None`"),
    (["a fault", None], "a list that holds `None`"),
    ([["a fault"]], "a list that holds a list"),
    ([{}], "a list that holds a dict"),
    ([True], "a list that holds `True`"),
])
def test_a_row_function_that_answers_no_list_of_texts_refuses_the_rule_and_passes_no_row(answer: object, shown: str) -> None:
    rule = graded(2, 2, lambda row: answer)
    says = (f"(value-not-data): have_table_rows_satisfying()'s `row` answered {shown} for row 1 of the table in notes/001.md. It answers a list of "
            "texts, one for each fault of the row, and an empty list for a row that is as it should be. An answer of another kind is not read as "
            "no fault, since the row would pass without having been judged: correct the function.")
    for judge in (rule.check, rule.warn, rule.violations):
        with pytest.raises(Refused, match=re.escape(says)) as refused:
            judge()
        assert refused.value.reason == "value-not-data"


@pytest.mark.parametrize("answer", [1, [1], 1.5])
def test_a_row_function_that_answers_a_number_is_refused_by_the_host_before_the_engine_reads_it(answer: object) -> None:
    # No number is data in any place of a rule, so Python's host refuses first, by the function's name; the row does not pass.
    with pytest.raises(ArchConfigError, match="which is no data that a rule takes there, so the rule judged nothing") as refused:
        graded(2, 2, lambda row: answer).violations()
    assert refused.value.reason == "author-function-answered-no-data"


def test_a_row_function_names_the_first_row_it_answered_so() -> None:
    def row(one: MdRow) -> Any:
        return False if (one.doc.rel_path, one.row_index) == ("notes/002.md", 2) else faults(one)

    with pytest.raises(Refused, match=re.escape("`row` answered `False` for row 3 of the table in notes/002.md.")):
        graded(3, 3, row).violations()


def test_an_empty_list_is_a_row_that_is_as_it_should_be_and_a_list_or_a_tuple_of_texts_its_faults() -> None:
    for judged in (graded(2, 2, lambda row: []).violations(), graded(2, 2, lambda row: ()).violations()):
        assert (judged.examined, len(judged)) == (2, 0)
    judged = graded(2, 2, faults).violations()
    assert (judged.examined, len(judged)) == (2, 2)
    assert [each.message for each in graded(1, 2, lambda row: ("one", "two") if row.row_index == 1 else []).violations()] == ["one", "two"]


def test_a_row_function_that_raises_at_one_row_among_many_refuses_the_rule_whole() -> None:
    asked: list[tuple[str, int]] = []

    def row(one: MdRow) -> list[str]:
        asked.append((one.doc.rel_path, one.row_index))
        if asked[-1] == ("notes/002.md", 1):
            raise ValueError("no grade here")
        return faults(one)

    rule = graded(3, 2, row)
    for judge in (rule.check, rule.warn, rule.violations):
        asked.clear()
        # Not a finding of the rows that were judged, nor a pass of the rest: the rule is refused, by the function's name.
        with pytest.raises(ArchConfigError, match=r"the function \(`row`\) raised ValueError: no grade here .*so the rule judged nothing") as refused:
            judge()
        assert refused.value.reason == "author-function-raised"
        # The four rows up to it were asked, and none after it.
        assert asked == [("notes/001.md", 0), ("notes/001.md", 1), ("notes/002.md", 0), ("notes/002.md", 1)]


# ---- an anchor rule's `ids` and a field's `split` that answer no list of texts (bug 1122) -------------------------------------------


def under(ids: Callable[[list[str]], Any], text: str = "# A\n\n## Two Words\n\n[x](#two-words)\n") -> Rule:
    """The link's fragment is GitHub's id of the heading it means; the rule's own `ids` decide whether it is one."""
    return links(corpus_from_text({"a.md": text})).should().resolve(anchor_rule={"name": "mine", "ids": ids, "keeps_html_anchor": lambda element, attribute: False})


def test_an_anchor_rule_that_answers_its_ids_judges_the_links_by_them() -> None:
    assert [each.message for each in under(lambda headings: [f"h{at}" for at, _ in enumerate(headings)]).violations()] == [
        'broken fragment: "#two-words" is no heading or anchor in this document under the mine anchor rule']
    same = under(lambda headings: ["a", "two-words"]).violations()
    assert (same.examined, len(same)) == (1, 0)
    with pytest.raises(ArchConfigError, match="anchors: the mine rule gave 1 ids for the 2 headings of a.md"):
        under(lambda headings: ["a"]).violations()


@pytest.mark.parametrize(("answer", "shown"), [
    (False, "`False`"),
    (True, "`True`"),
    (None, "`None`"),
    ("x", 'the text "x"'),
    ("xy", 'the text "xy"'),
    ({"a": "b"}, "a dict"),
    (["a", None], "a list that holds `None`"),
    ([True, False], "a list that holds `True`"),
])
def test_ids_that_answer_no_list_of_texts_refuse_the_rule_and_never_stand_in_githubs(answer: object, shown: str) -> None:
    rule = under(lambda headings: answer)
    says = (f"(value-not-data): `ids` of the mine anchor rule (`anchor_rule`) answered {shown} for the 2 headings of a.md. It answers a list of "
            "texts, one id for each heading, in order. An answer of another kind is not read as GitHub's ids, since the links would be judged by a "
            "rule their author did not write: correct the function.")
    for judge in (rule.check, rule.warn, rule.violations):
        with pytest.raises(Refused, match=re.escape(says)) as refused:
            judge()
        assert refused.value.reason == "value-not-data"


def test_ids_that_answer_a_number_are_refused_by_the_host_before_the_engine_reads_them() -> None:
    for answer in (2, [1, 2]):
        with pytest.raises(ArchConfigError, match="which is no data that a rule takes there, so the rule judged nothing") as refused:
            under(lambda headings, answer=answer: answer, "# A\n\n## Two Words\n\n[x](#2)\n").violations()  # type: ignore[misc]
        assert refused.value.reason == "author-function-answered-no-data"


def aliased(aliases: Callable[[str], Any], fragment: str) -> Rule:
    """A link to `#fragment`, under a rule whose ids are `h0` and `h1`."""
    c = corpus_from_text({"a.md": f"# A\n\n## Two Words\n\n[x](#{fragment})\n"})
    return links(c).should().resolve(anchor_rule={
        "name": "mine", "ids": lambda headings: [f"h{at}" for at, _ in enumerate(headings)], "aliases": aliases, "keeps_html_anchor": lambda element, attribute: False})


def test_aliases_that_answer_a_list_or_none_are_the_other_fragments_of_an_id() -> None:
    assert [len(aliased(lambda name: [f"p-{name}"], to).violations()) for to in ("p-h1", "q-h1")] == [0, 1]
    nones: list[object] = [[], (), None]
    for none in nones:

        def aliases(name: str, none: object = none) -> object:
            return none

        assert [len(aliased(aliases, to).violations()) for to in ("h1", "p-h1")] == [0, 1]


@pytest.mark.parametrize(("answer", "fragment", "shown"), [
    ([None], "null", "a list that holds `None`"),
    ([True], "true", "a list that holds `True`"),
    (False, "h1", "`False`"),
    ("h1", "h1", 'the text "h1"'),
    ({"a": "b"}, "h1", "a dict"),
])
def test_aliases_that_answer_no_list_of_texts_refuse_the_rule(answer: object, fragment: str, shown: str) -> None:
    rule = aliased(lambda name: answer, fragment)
    says = (f'(value-not-data): `aliases` of the mine anchor rule (`anchor_rule`) answered {shown} for the id "h0". It answers a list of texts, '
            "the other fragments the id answers to, and an empty list for none.")
    for judge in (rule.check, rule.warn, rule.violations):
        with pytest.raises(Refused, match=re.escape(says)) as refused:
            judge()
        assert refused.value.reason == "value-not-data"


def test_aliases_that_answer_a_set_or_a_number_are_refused_by_the_host_before_the_engine_reads_them() -> None:
    answers: list[object] = [{"p-h1"}, [1], 1]
    for answer in answers:

        def aliases(name: str, answer: object = answer) -> object:
            return answer

        with pytest.raises(ArchConfigError, match="which is no data that a rule takes there, so the rule judged nothing") as refused:
            aliased(aliases, "p-h1").violations()
        assert refused.value.reason == "author-function-answered-no-data"


def tags(split: Callable[[str], Any]) -> Rule:
    """The value "a, bad" satisfies `one_of` whole; its part "bad" does not."""
    return docs(corpus_from_text({"n.md": "# N\n\n**Tags:** a, bad\n"})).should().have_field(label="Tags", forms=["bold"], split=split, one_of=pattern("^a(, bad)?$"))


def test_a_split_that_answers_a_list_is_the_values() -> None:
    assert [each.message for each in tags(lambda value: value.split(", ")).violations()] == ["'bad' (Tags, line 3) does not match /^a(, bad)?$/"]
    assert len(tags(lambda value: ["a"]).violations()) == 0
    assert [each.message for each in tags(lambda value: []).violations()] == ["Tags at line 3 has no value this rule can read"]


@pytest.mark.parametrize(("answer", "shown"), [(False, "`False`"), (True, "`True`"), (None, "`None`"), ("a", 'the text "a"'), ({"a": "b"}, "a dict")])
def test_a_split_that_answers_no_list_refuses_the_rule_and_never_stands_in_the_value_unsplit(answer: object, shown: str) -> None:
    rule = tags(lambda value: answer)
    says = (f'(value-not-data): `split` of the field Tags answered {shown} for the value "a, bad" at line 3. It answers a list of texts, the values '
            "the one value holds. An answer of another kind is not read as the value unsplit, since its parts would not be judged: correct the function.")
    for judge in (rule.check, rule.violations):
        with pytest.raises(Refused, match=re.escape(says)) as refused:
            judge()
        assert refused.value.reason == "value-not-data"


# ---- `mentions(resolve=)` under an anchor rule of the author's (bug 1136) ----------------------------------------------------------


def over_the_target(ids: Callable[[list[str]], Any], handed: list[str], to: str = "#two-words", *, keeps: bool = False, aliases: Callable[[str], list[str]] = lambda name: []) -> list[Rule]:
    """A rule by a predicate over a mention's target, and one by a condition; the link's fragment is, by default, GitHub's id of the heading it means."""
    c = corpus_from_text({"a.md": f'# A\n\n<a id="kept"></a>\n\n## Two Words\n\nSee [plan 1]({to}).\n'})
    every = mentions(c, pattern=pattern(r"plan \d"), resolve={"anchor_rule": {
        "name": "mine", "ids": ids, "aliases": aliases, "keeps_html_anchor": lambda element, attribute: keeps}})

    def hits(mention: MdMention) -> bool:
        assert mention.link is not None and mention.link.target.kind == "self" and mention.link.target.fragment is not None
        handed.append(mention.link.target.fragment.kind)
        return handed[-1] == "found"

    return [
        every.that().satisfy(define_predicate("link to no anchor", lambda mention: not hits(mention))).should().not_exist(),
        every.should().satisfy(define_condition("link to an anchor", each(hits, "links to no anchor"))),
    ]


@pytest.mark.parametrize(("ids", "fragment", "count"), [(["h0", "h1"], "absent", 1), (["a", "two-words"], "found", 0)])
def test_a_mentions_target_is_read_by_the_authors_own_anchor_rule(ids: list[str], fragment: str, count: int) -> None:
    handed: list[str] = []
    for rule in over_the_target(lambda headings: ids, handed):
        assert len(rule.violations()) == count
        assert set(handed) == {fragment}
        handed.clear()


@pytest.mark.parametrize(("answer", "says"), [
    (False, "(value-not-data): `ids` of the mine anchor rule (`anchor_rule`) answered `False` for the 2 headings of a.md."),
    (None, "(value-not-data): `ids` of the mine anchor rule (`anchor_rule`) answered `None` for the 2 headings of a.md."),
    (["a", None], "(value-not-data): `ids` of the mine anchor rule (`anchor_rule`) answered a list that holds `None` for the 2 headings of a.md."),
    (["h0"], "anchors: the mine rule gave 1 ids for the 2 headings of a.md; it must give one id per heading, in order."),
])
def test_ids_that_break_their_contract_refuse_a_rule_over_mentions_and_hand_it_no_target(answer: object, says: str) -> None:
    handed: list[str] = []
    for rule in over_the_target(lambda headings: answer, handed):
        for judge in (rule.check, rule.warn, rule.violations):
            with pytest.raises(ArchConfigError, match=re.escape(says)):
                judge()
    assert handed == []


def test_a_mentions_target_is_read_by_the_authors_aliases_and_kept_anchors_too() -> None:
    def ids(headings: list[str]) -> list[str]:
        return [f"h{at}" for at, _ in enumerate(headings)]

    handed: list[str] = []
    for with_it, without in zip(over_the_target(ids, handed, "#p-h1", aliases=lambda name: [f"p-{name}"]), over_the_target(ids, handed, "#p-h1"), strict=True):
        assert (len(with_it.violations()), len(without.violations()), handed) == (0, 1, ["found", "absent"])
        handed.clear()
    for with_it, without in zip(over_the_target(ids, handed, "#kept", keeps=True), over_the_target(ids, handed, "#kept"), strict=True):
        assert (len(with_it.violations()), len(without.violations()), handed) == (0, 1, ["found", "absent"])
        handed.clear()
