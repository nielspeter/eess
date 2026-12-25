"""A predicate, a condition and a plain function that a rule's author wrote, over eess-md's elements (plan 0686, tasks 83 and 85): each
is handed a typed record of what the engine read, a rule fails by what it reads there, and whatever a function does that is no answer
refuses the rule by name. Through `violations()` and `check()`, on the engine as it is installed."""

from __future__ import annotations

import dataclasses
import json
import pathlib
from collections.abc import Callable, Iterator
from typing import Any, get_type_hints

import eess_binding
import pytest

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
    Rule,
    corpus,
    corpus_from_text,
    define_condition,
    define_predicate,
    docs,
    each,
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
    yield MdDocument, lambda test: docs(c).should().satisfy(define_condition("be b", each(test, "no"))), lambda d: d.rel_path == "docs/b.md" and not d.frozen, [("docs/a.md", 1)]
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


def test_every_field_the_description_says_is_sent_and_nothing_is_sent_that_it_does_not_say(
        c: Corpus, tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    # `check:api` names this test as what holds eess-md's description of its elements to its engine (`HELD_BY`, scripts/check-api.mjs).
    # A parsed code block is not among them: no parser of the author's is run from Python yet.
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
    (tmp_path / "docs").mkdir()
    (tmp_path / "docs/a.md").write_text("# A\n\nSee `src/a.py:1` and src/a.py:1-2.\n", encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    assert pointers(corpus(roots=["docs/**"])).that().satisfy(every).should().resolve().violations().examined == 2
    fields, kinds = described(), {"url": "MdLink", "groups": "MdMention", "cells": "MdRow", "depth": "MdSectionElement", "mark": "MdTaskItem",
                                  "form": "MdTerm", "startLine": "MdPointer"}
    seen = set()
    for view in sent:
        if isinstance(view, str):
            continue
        [name] = [kind for member, kind in kinds.items() if member in view]
        seen.add(name)
        # `get` is a function in TypeScript, sent as what it answers for each role: no field of Python's record.
        only_typescript = {f for f in view if f.startswith("$")} | ({"get"} if name == "MdRow" else set())
        assert set(view) - only_typescript <= set(fields[name]), (name, view)
        assert {f for f, optional in fields[name].items() if not optional} <= set(view), (name, view)
        assert set(view["doc"]) == {"$document", "file", "frozen"}
        # The records one holds, as far as these documents have them, field for field too.
        for member, part in (("block", "MdLinkBlock"), ("definition", "MdLinkDefinition"), ("link", "MdMentionLink"), ("span", "MdMentionSpan"), ("table", "MdTable")):
            if isinstance(view.get(member), dict):
                assert {f for f, optional in fields[part].items() if not optional} <= set(view[member]) <= set(fields[part]), (part, view)
                seen.add(part)
    assert seen == {*kinds.values(), "MdLinkBlock", "MdLinkDefinition", "MdMentionLink", "MdMentionSpan", "MdTable"}
    # And each record's fields are the description's, by Python's names.
    for name, said in fields.items():
        record = getattr(eess_md, {"CodeBlockVerdict": "ParsedCodeBlockVerdict"}.get(name, name))
        assert len(dataclasses.fields(record)) == len(said) == len(get_type_hints(record)), name


def test_a_list_of_records_that_is_not_there_is_none_and_no_error() -> None:
    # `MdLink.block_path` is the first list of records that may be left out: its reader makes a tuple of each, and of none, `None`.
    sent = {"doc": {"file": "/r/a.md", "relPath": "a.md", "frozen": False}, "url": "b.md", "text": "b", "line": 3, "external": False}
    assert (MdLink._of(sent).block_path, MdLink._of({**sent, "blockPath": None}).block_path) == (None, None)
    path = MdLink._of({**sent, "blockPath": [{"line": 3, "text": "See"}], "sectionPath": ["A"]})
    assert (path.block_path, path.section_path) == ((eess_md.MdLinkBlock(line=3, text="See"),), ("A",))
    # A field that is not optional and was not sent is an error, never a value.
    with pytest.raises(KeyError, match="url"):
        MdLink._of({key: value for key, value in sent.items() if key != "url"})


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
    (lambda d: d.text, "author-function-raised", "raised AttributeError: 'MdDocument' object has no attribute 'text'"),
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
