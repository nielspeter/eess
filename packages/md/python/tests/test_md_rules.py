"""eess-md's rules in Python (plan 0686, task 82; ADR-027 clauses 2 to 4). That each plan recorded of TypeScript's is the one its
rule makes here is the case replay's (`scripts/api/replay-python.test.mjs`); this holds what no recorded plan has, each written as
TypeScript's builder writes it, and what is refused where it is written."""

from __future__ import annotations

import json
import pathlib
import textwrap
import traceback
from collections.abc import Callable
from typing import Any

import jsonschema
import pytest

import eess
import eess.internal
import eess_md
from eess_md import (
    ArchConfigError,
    Corpus,
    LinkResolve,
    Predicate,
    are_frozen,
    are_live,
    code_blocks,
    corpus,
    corpus_from_text,
    define_predicate,
    docs,
    fields,
    github_anchors,
    have_section,
    have_table,
    have_table_rows_satisfying,
    have_title,
    in_documents,
    links,
    longest_of,
    mentions,
    parse_code_blocks,
    pattern,
    pointers,
    predicate_have_field,
    rows,
    sections,
    sections_at_depth,
    sections_with_code_pointer,
    task_items,
    terms,
    until_delimiter,
    vocabulary,
)
from eess_md.rules.adr import adr_enforcement
from eess_md.rules.ledger import honesty_at_close

REPO = pathlib.Path(__file__).resolve().parents[4]
API = json.loads((REPO / "native/api/eess-md.json").read_text(encoding="utf-8"))
KERNEL = json.loads((REPO / "native/api/kernel.json").read_text(encoding="utf-8"))
SCHEMA = json.loads((REPO / "native/conformance/eess-plan-1.schema.json").read_text(encoding="utf-8"))
MD = "@nielspeter/eess-md"

c = corpus(roots=["docs/**/*.md"])


def made(name: str, *args: Any, of: str = MD) -> dict[str, Any]:
    """A call of the family's as a plan has it."""
    return {"chain": [{"name": name, "from": of, "args": [*args]}]}


def hand(number: int) -> dict[str, Any]:
    return {"host": number, "as": "function", "description": ""}


def regex(text: str, flags: str = "") -> dict[str, str]:
    return {"regex": text, "flags": flags}


C = made("corpus", {"roots": ["docs/**/*.md"]})


def last(chain: eess.internal.Chain) -> Any:
    """What the last step of a chain was given, as the plan has it."""
    return chain._chain()[-1]["args"]


def value(given: Any) -> Any:
    """A value of eess-md's as a rule's plan has it."""
    return given.in_plan(eess.internal.Writing())


# ---- what no recorded plan has (`scripts/api/not-replayed.json`), as TypeScript's builder writes it ------------------------------


def test_the_functions_that_no_recorded_plan_calls() -> None:
    row: Callable[[object], list[str]] = lambda cells: []
    condition = docs(c).should().satisfy
    assert last(condition(have_section("A", depth=2, satisfying=sections_with_code_pointer()))) == [
        made("haveSection", "A", {"depth": 2, "satisfying": made("sectionsWithCodePointer")})]
    assert last(condition(have_table(section=pattern("^A$"), columns=[pattern("x")]))) == [
        made("haveTable", {"columns": [regex("x")], "section": regex("^A$")})]
    assert last(condition(have_table_rows_satisfying(section="A", columns={"my_col": pattern("x")}, row=row))) == [
        made("haveTableRowsSatisfying", {"columns": {"my_col": regex("x")}, "row": hand(0), "section": "A"})]
    assert last(condition(have_title())) == [made("haveTitle")]
    assert last(condition(have_title("A"))) == [made("haveTitle", "A")]
    label = dict[str, Any](label="S", forms=["bold"])
    assert last(docs(c).should().have_field(**label, value=longest_of(["a b", "a"]))) == [
        {"label": "S", "forms": ["bold"], "value": made("longestOf", ["a b", "a"])}]
    assert last(docs(c).should().have_field(**label, value=until_delimiter([";"]))) == [
        {"label": "S", "forms": ["bold"], "value": made("untilDelimiter", [";"])}]
    assert last(links(c).should().resolve(anchor_rule=github_anchors())) == [{"anchorRule": made("githubAnchors")}]


def test_the_options_that_no_recorded_plan_has() -> None:
    lower = str.lower
    resolve: LinkResolve = {"try_index": "index.md", "root_dir": "docs", "resolve_directories": False, "anchor_rule": {
        "name": "mine", "ids": list, "aliases": lambda anchor: [anchor], "keeps_html_anchor": lambda element, attribute: True,
        "directory_pages": ["index.md"]}}
    resolved = {"tryIndex": "index.md", "rootDir": "docs", "resolveDirectories": False, "anchorRule": {
        "name": "mine", "ids": hand(0), "aliases": hand(1), "keepsHtmlAnchor": hand(2), "directoryPages": ["index.md"]}}
    assert last(links(c).that().have_live_targets(**resolve)) == [resolved]
    assert last(links(c).should().be_linked_back(**resolve)) == [resolved]
    assert last(mentions(c, pattern=pattern("x"), resolve=resolve)) == [C, {"pattern": regex("x"), "resolve": resolved}]
    assert last(terms(c, label=pattern("x"), value=lower)) == [C, {"label": regex("x"), "value": hand(0)}]
    assert last(docs(c).should().have_table(columns=[pattern("x")], section="A")) == [{"columns": [regex("x")], "section": "A"}]
    assert last(docs(c).should().agree_with_folder(
        field={"label": "S", "aliases": ["T"], "forms": ["bold"], "value": lower, "region": {"section": "A", "depth": 2}},
        groups=[{"values": ["a"], "folders": "rest"}], direction="both")) == [{
            "field": {"label": "S", "aliases": ["T"], "forms": ["bold"], "value": hand(0), "region": {"section": "A", "depth": 2}},
            "groups": [{"values": ["a"], "folders": "rest"}], "direction": "both"}]
    reading = predicate_have_field(label="S", aliases=["T"], forms=["bold"], value=lower, split=str.split, region="header", one_of=pattern("x"))
    assert value(reading) == made("predicateHaveField", {
        "label": "S", "aliases": ["T"], "forms": ["bold"], "value": hand(0), "split": hand(1), "region": "header", "oneOf": regex("x")})
    assert value(vocabulary(c, terms=["a"], normalize=lower)) == made("vocabulary", C, {"terms": ["a"], "normalize": hand(0)})
    assert value(corpus(roots=["a"], expect_empty_frozen=["b"])) == made("corpus", {"roots": ["a"], "expectEmptyFrozen": ["b"]})
    assert value(corpus_from_text({"my_doc.md": "# A"}, root="/r", expect_empty_roots=["a"], expect_empty_frozen=["b"])) == made(
        "corpusFromText", {"my_doc.md": "# A"}, {"root": "/r", "expectEmptyRoots": ["a"], "expectEmptyFrozen": ["b"]})


def preset(call: Callable[..., Any], monkeypatch: pytest.MonkeyPatch, **options: object) -> dict[str, Any]:
    """What a preset is called with, as its plan has it: nothing is judged."""
    called = list[eess.internal.Made]()
    monkeypatch.setattr(eess_md._runtime.HOOK, "preset", called.append)
    call(c, **options)
    return called[0].in_plan(eess.internal.Writing())


def test_the_presets_options(monkeypatch: pytest.MonkeyPatch) -> None:
    shared: dict[str, Any] = {"expect_empty": True, "format": "json", "reason": "why", "report": "raise"}
    planned = {"expectEmpty": True, "format": "json", "reason": "why", "report": "throw"}
    assert preset(adr_enforcement, monkeypatch, tiers=[1, 2], **shared) == made("adrEnforcement", C, {"tiers": [1, 2], **planned}, of=f"{MD}/rules/adr")
    assert preset(honesty_at_close, monkeypatch, **shared) == made("honestyAtClose", C, planned, of=f"{MD}/rules/ledger")


def test_that_list_is_the_replays() -> None:
    # The two tests above write each of these; one that is new is replayed, or written there.
    listed = json.loads((REPO / "scripts/api/not-replayed.json").read_text(encoding="utf-8"))["python"]["eess-md"]
    assert len(listed["calls"]) == 7 and len(listed["options"]) == 33


# ---- a plan is what the schema says -----------------------------------------------------------------------------------------------


def test_a_plan_is_as_every_host_writes_it() -> None:
    parsed = parse_code_blocks(c, language="mermaid", budget={"start_up_ms": 5}, parser={
        "name": "p", "version": "1", "canaries": [{"text": "x", "expect": "invalid"}], "parse": lambda texts, options: []})
    rules: list[eess.Rule] = [
        docs(c).that().reside_in_folder("docs/adr/**").should().have_section("Enforcement", depth=2).and_should().have_title().rule(id="a"),
        links(c).that().are_internal().and_().satisfy(in_documents(are_live())).should().resolve(),
        pointers(c).that().are_live().should().resolve(paths="exact").excluding("a", eess_md.silent("b")),
        task_items(c, marks={"~": "open"}).that().are_open().should().not_exist().expect_empty(),
        rows(c, columns={"name": pattern("^Name$")}).should().satisfy(eess_md.define_condition("ok", lambda found, context: [])),
        sections(c).that().are_at_depth(2).should().have_content(),
        fields(c, label="Status", forms=["bold"]).should().resolve_against(vocabulary(c, terms=["a"])),
        code_blocks(parsed).should().parse(),
        mentions(c, pattern=pattern("x")).should().be_linked(),
    ]
    schema = jsonschema.Draft202012Validator({"$ref": "#/$defs/plan-with-no-null", "$defs": SCHEMA["$defs"]})
    for rule in rules:
        schema.validate(rule.plan())
        assert rule.plan()["chain"][0]["from"] == MD and all("from" not in step for step in rule.plan()["chain"][1:])


# ---- what is refused as it is written -----------------------------------------------------------------------------------------------

REFUSED: list[tuple[Callable[[], object], str, str]] = [
    (lambda: docs(c).should().have_section("A", depth=9), "have_section", "have_section: depth must be an integer from 1 to 6 (a heading's level), got 9"),
    (lambda: sections_at_depth(9), "sections_at_depth", "are_at_depth: depth must be an integer from 1 to 6 (a heading's level), got 9"),
    (lambda: mentions(c, pattern=pattern("x*")), "mentions", "mentions: the pattern /x*/ matches the empty string, so every position in every document would be a mention. Write a pattern that needs at least one character."),
    (lambda: mentions(c, pattern=pattern("x"), keep_backticks=True).should().appear_in_the_cited_file(), "appear_in_the_cited_file", 'appear_in_the_cited_file() reads the pattern\'s named groups "name", "path"; /x/ has no "name", "path". Name them with (?<name>…), for example.'),
    (lambda: docs(c).should().agree_with_path(path=pattern("a"), title=pattern("b")), "agree_with_path", "agree_with_path: path /a/ has no named group `value`; write the part to compare as (?<value>…)"),
    (lambda: task_items(c, marks={"~~": "open"}), "task_items", "box mark '~~' is not one grapheme; a mark is the one character a reader sees between the brackets."),
]


def test_a_sentence_of_the_engines_that_writes_a_call_writes_typescripts_yet() -> None:
    # Its names are Python's and its syntax is not (plan 0686, task 114). When it is Python's, this test goes.
    with pytest.raises(ArchConfigError) as refused:
        mentions(c, pattern=pattern("x")).should().appear_in_the_cited_file()
    assert "write mentions(corpus, { pattern, keep_backticks: true })" in str(refused.value)


@pytest.mark.parametrize(("write", "subject", "says"), REFUSED, ids=[subject for _, subject, _ in REFUSED])
def test_what_eess_md_refuses_of_a_step_is_refused_on_its_line(write: Callable[[], object], subject: str, says: str) -> None:
    with pytest.raises(ArchConfigError) as refused:
        write()
    assert (refused.value.subject, str(refused.value)) == (subject, says)
    # The author's line is the last of a file that is not eess's: nothing of the rule is written after it.
    mine = [frame for frame in traceback.extract_tb(refused.value.__traceback__) if frame.filename == __file__]
    assert mine[-1].name == "<lambda>"


def test_the_two_commonest_mistakes_are_told_what_to_write() -> None:
    wrong: Any
    predicate = "`predicate` takes a `Predicate`, and was given a function"
    mistakes: list[tuple[Callable[[], object], str]] = [
        (lambda: docs(c).that().have_name_matching(wrong), '`pattern` takes a `Pattern`, and was given "^ADR": write `pattern(r"^ADR")`'),
        (lambda: docs(c).that().satisfy(wrong), f"{predicate}: write `are_live()`"),
        (lambda: eess_md.not_(wrong), f"{predicate}: write `are_live()`"),
        (lambda: in_documents(wrong), f"{predicate} that makes a `Condition`"),
        (lambda: in_documents(wrong), f'{predicate}: write `define_predicate("what it says", …)`'),
    ]
    for wrong, (write, told) in zip(("^ADR", are_live, are_live, eess_md.have_title, lambda each: True), mistakes, strict=True):
        with pytest.raises(TypeError) as refused:
            write()
        assert str(refused.value) == told


def test_a_corpus_is_what_a_rule_is_about() -> None:
    wrong: Any
    for wrong in ("docs", {"a.md": "# A"}, are_live()):
        with pytest.raises(TypeError, match=r"^`corpus` takes a `Corpus`, and was given "):
            docs(wrong)
    predicate: Predicate[object] = define_predicate("mine", lambda each: True)
    assert isinstance(c, Corpus) and isinstance(links(c).that().satisfy(predicate), eess.internal.Chain)


# ---- nothing is judged yet, and nothing says it was ---------------------------------------------------------------------------------


def test_no_terminal_and_no_preset_passes_before_a_rule_can_be_judged() -> None:
    rule = docs(c).that().satisfy(are_frozen()).should().not_exist()
    judged: list[Callable[[], object]] = [
        rule.check, rule.warn, rule.violations, rule.request, lambda: adr_enforcement(c), lambda: honesty_at_close(c, report="return")]
    for judge in judged:
        with pytest.raises(ArchConfigError, match="writes rules and judges none yet, so nothing was checked") as refused:
            judge()
        assert refused.value.reason == "not-judged-yet"


def test_the_example_the_package_opens_with_is_a_rule() -> None:
    lines = [line for line in (eess_md.__doc__ or "").splitlines() if line.startswith("    ")]
    assert lines[-1].endswith(".check()")
    with pytest.raises(ArchConfigError, match="judges none yet"):  # it is written, and asked of its terminal
        exec(textwrap.dedent("\n".join(lines)), {})


# ---- the package -------------------------------------------------------------------------------------------------------------------


def test_one_dialect_is_enough_to_install() -> None:
    # Plan 0089: what a rule file needs of the kernel, its dialect hands on. The kernel's own root is what there is to hand on.
    assert {*eess.__all__} <= {*eess_md.__all__}
    assert all(getattr(eess_md, name) is getattr(eess, name) for name in eess.__all__)
    assert len({*eess_md.__all__}) == len(eess_md.__all__)


def test_every_call_a_rule_is_written_with_is_offered_or_left_out_by_name() -> None:
    from eess_md._steps import SPELLING

    left_out = {"correspondence"}
    offered = {f["name"] for f in API["functions"] if f["role"] in ("entry", "value") and f["entryPoints"][0] == "."} - left_out
    assert offered - {name for name in offered if hasattr(eess_md, SPELLING.get(name, name))} == set()
    assert not any(hasattr(eess_md, SPELLING.get(f["name"], f["name"])) for f in API["functions"] if f["role"] in ("query", "judge"))
