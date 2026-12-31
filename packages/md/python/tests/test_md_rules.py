"""eess-md's rules in Python (plan 0686, task 82; ADR-027 clauses 2 to 4). That each plan recorded of TypeScript's is the one its
rule makes here is the case replay's (`scripts/api/replay-python.test.mjs`); this holds what no recorded plan has, each written as
TypeScript's builder writes it, and what is refused where it is written."""

from __future__ import annotations

import inspect
import json
import pathlib
import re
import textwrap
import traceback
import types
from collections.abc import Callable
from typing import Any

import jsonschema
import pytest

import eess
import eess.internal
import eess_md
from eess_md import (
    ArchConfigError,
    ArchRuleError,
    Corpus,
    EngineFault,
    LinkResolve,
    Predicate,
    Refused,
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

#: What a chain names is this call, whatever it read: each is written here, and `test_md_judged.py` judges.
c = corpus(roots=["docs/**/*.md"], cwd=str(REPO))


def made(name: str, *args: Any, of: str = MD) -> dict[str, Any]:
    """A call of the family's as a plan has it."""
    return {"chain": [{"name": name, "from": of, "args": [*args]}]}


def hand(number: int) -> dict[str, Any]:
    return {"host": number, "as": "function", "description": ""}


def regex(text: str, flags: str = "") -> dict[str, str]:
    return {"regex": text, "flags": flags}


C = made("corpus", {"roots": ["docs/**/*.md"], "cwd": str(REPO)})


# ---- what no recorded plan has (`scripts/api/not-replayed.json`), as TypeScript's builder writes it ------------------------------


ROW: Callable[[object], list[str]] = lambda cells: []
FIELD = dict[str, Any](label="S", forms=["bold"])
RESOLVE: LinkResolve = {"try_index": "index.md", "root_dir": "docs", "resolve_directories": False, "anchor_rule": {
    "name": "mine", "ids": list, "aliases": lambda anchor: [anchor], "keeps_html_anchor": lambda element, attribute: True,
    "directory_pages": ["index.md"]}}
RESOLVED = {"tryIndex": "index.md", "rootDir": "docs", "resolveDirectories": False, "anchorRule": {
    "name": "mine", "ids": hand(0), "aliases": hand(1), "keepsHtmlAnchor": hand(2), "directoryPages": ["index.md"]}}


def step(name: str, *args: Any) -> dict[str, Any]:
    return {"name": name, "args": [*args]}


# What writes it, and what its plan ends in: a rule's last step, or a value of eess-md's.
NOT_REPLAYED: list[tuple[Callable[[], Any], dict[str, Any]]] = [
    (lambda: docs(c).should().satisfy(have_section("A", depth=2, satisfying=sections_with_code_pointer())),
     step("satisfy", made("haveSection", "A", {"depth": 2, "satisfying": made("sectionsWithCodePointer")}))),
    (lambda: docs(c).should().satisfy(have_table(section=pattern("^A$"), columns=[pattern("x")])),
     step("satisfy", made("haveTable", {"columns": [regex("x")], "section": regex("^A$")}))),
    (lambda: docs(c).should().satisfy(have_table_rows_satisfying(section="A", columns={"my_col": pattern("x")}, row=ROW)),
     step("satisfy", made("haveTableRowsSatisfying", {"columns": {"my_col": regex("x")}, "row": hand(0), "section": "A"}))),
    (lambda: docs(c).should().satisfy(have_title()), step("satisfy", made("haveTitle"))),
    (lambda: docs(c).should().satisfy(have_title("A")), step("satisfy", made("haveTitle", "A"))),
    (lambda: docs(c).should().have_field(**FIELD, value=longest_of(["a b", "a"])),
     step("haveField", {"label": "S", "forms": ["bold"], "value": made("longestOf", ["a b", "a"])})),
    (lambda: docs(c).should().have_field(**FIELD, value=until_delimiter([";"])),
     step("haveField", {"label": "S", "forms": ["bold"], "value": made("untilDelimiter", [";"])})),
    (lambda: docs(c).should().have_table(columns=[pattern("x")], section="A"), step("haveTable", {"columns": [regex("x")], "section": "A"})),
    (lambda: docs(c).should().agree_with_folder(
        field={"label": "S", "aliases": ["T"], "forms": ["bold"], "value": str.lower, "region": {"section": "A", "depth": 2}},
        groups=[{"values": ["a"], "folders": "rest"}], direction="both"),
     step("agreeWithFolder", {
         "field": {"label": "S", "aliases": ["T"], "forms": ["bold"], "value": hand(0), "region": {"section": "A", "depth": 2}},
         "groups": [{"values": ["a"], "folders": "rest"}], "direction": "both"})),
    (lambda: links(c).should().resolve(anchor_rule=github_anchors()), step("resolve", {"anchorRule": made("githubAnchors")})),
    (lambda: links(c).that().have_live_targets(**RESOLVE), step("haveLiveTargets", RESOLVED)),
    (lambda: links(c).should().be_linked_back(**RESOLVE), step("beLinkedBack", RESOLVED)),
    (lambda: mentions(c, pattern=pattern("x"), resolve=RESOLVE), {**step("mentions", C, {"pattern": regex("x"), "resolve": RESOLVED}), "from": MD}),
    (lambda: terms(c, label=pattern("x"), value=str.lower), {**step("terms", C, {"label": regex("x"), "value": hand(0)}), "from": MD}),
    (lambda: predicate_have_field(
        label="S", aliases=["T"], forms=["bold"], value=str.lower, split=str.split, region="header", one_of=pattern("x")),
     made("predicateHaveField", {
         "label": "S", "aliases": ["T"], "forms": ["bold"], "value": hand(0), "split": hand(1), "region": "header", "oneOf": regex("x")})),
    (lambda: vocabulary(c, terms=["a"], normalize=str.lower), made("vocabulary", C, {"terms": ["a"], "normalize": hand(0)})),
    (lambda: corpus(roots=["README.md"], frozen=["b"], cwd=str(REPO), expect_empty_frozen=["b"]),
     made("corpus", {"roots": ["README.md"], "frozen": ["b"], "cwd": str(REPO), "expectEmptyFrozen": ["b"]})),
    (lambda: corpus_from_text(
        {"my_doc.md": "# A"}, root="/r", roots=["*.md", "a"], frozen=["b"], expect_empty_roots=["a"], expect_empty_frozen=["b"]),
     made("corpusFromText", {"my_doc.md": "# A"}, {
         "roots": ["*.md", "a"], "frozen": ["b"], "expectEmptyRoots": ["a"], "expectEmptyFrozen": ["b"], "root": "/r"})),
]
SHARED: dict[str, Any] = {"expect_empty": True, "format": "json", "reason": "why", "report": "raise"}
PLANNED = {"expectEmpty": True, "format": "json", "reason": "why", "report": "throw"}
PRESETS: list[tuple[Callable[[], object], dict[str, Any]]] = [
    (lambda: adr_enforcement(c, tiers=[1, 2], **SHARED), made("adrEnforcement", C, {"tiers": [1, 2], **PLANNED}, of=f"{MD}/rules/adr")),
    (lambda: honesty_at_close(c, **SHARED), made("honestyAtClose", C, PLANNED, of=f"{MD}/rules/ledger")),
]


@pytest.mark.parametrize(("write", "plan"), NOT_REPLAYED)
def test_what_no_recorded_plan_has_is_written_as_typescripts(write: Callable[[], Any], plan: dict[str, Any]) -> None:
    written = write()
    assert (written._chain()[-1] if isinstance(written, eess.internal.Chain) else written.in_plan(eess.internal.Writing())) == plan


@pytest.mark.parametrize(("call", "plan"), PRESETS)
def test_so_is_a_preset(monkeypatch: pytest.MonkeyPatch, call: Callable[[], object], plan: dict[str, Any]) -> None:
    called = list[eess.internal.Made]()
    monkeypatch.setattr(eess_md._runtime.HOOK, "preset", called.append)  # nothing is judged
    call()
    assert called[0].in_plan(eess.internal.Writing()) == plan


def in_plans(plan: Any) -> set[str]:
    """Each call of a plan by its name, and each option it was given (`mentions resolve.tryIndex`)."""
    def options(value: Any, at: str) -> set[str]:
        if isinstance(value, list):
            return set().union(*(options(one, at) for one in value))
        if not isinstance(value, dict) or value.keys() & {"chain", "host", "regex"}:
            return set()
        return set().union(*({f"{at}{key}"} | options(one, f"{at}{key}.") for key, one in value.items()))

    if isinstance(plan, list):
        return set().union(*map(in_plans, plan))
    if not isinstance(plan, dict):
        return set()
    own = {plan["name"]} | {f"{plan['name']} {option}" for option in options(plan["args"], "")} if "args" in plan else set()
    return own.union(*map(in_plans, plan.values()))


def test_each_that_no_recorded_plan_has_is_written_here() -> None:
    listed = json.loads((REPO / "scripts/api/not-replayed.json").read_text(encoding="utf-8"))["python"]["eess-md"]
    named = {name.partition(" ")[0].rpartition(".")[2] + "".join(name.partition(" ")[1:]) for name in [*listed["calls"], *listed["options"]]}
    assert len(named) == len(listed["calls"]) + len(listed["options"])
    assert named - in_plans([plan for _, plan in [*NOT_REPLAYED, *PRESETS]]) == set()


# ---- a plan is what the schema says -----------------------------------------------------------------------------------------------


def test_a_plan_is_as_every_host_writes_it() -> None:
    parsed = parse_code_blocks(c, language="mermaid", budget={"start_up_ms": 5}, parser={
        "name": "p", "version": "1", "canaries": [{"text": "x", "expect": "invalid"}], "parse": lambda texts, options: []})
    rules: list[eess.Rule] = [
        docs(c).that().reside_in_folder("docs/adr/**").should().have_section("Enforcement", depth=2).and_should().have_title().rule(id="a"),
        links(c).that().are_internal().and_().satisfy(in_documents(are_live())).should().resolve(),
        pointers(c).that().are_live().should().resolve(paths="exact").excluding("a", eess_md.silent("b", "why")),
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


@pytest.mark.parametrize(("write", "subject", "says"), REFUSED, ids=[subject for _, subject, _ in REFUSED])
def test_what_eess_md_refuses_of_a_step_is_refused_on_its_line(write: Callable[[], object], subject: str, says: str) -> None:
    with pytest.raises(ArchConfigError) as refused:
        write()
    assert (refused.value.subject, str(refused.value)) == (subject, says)
    # The author's line is the last of a file that is not eess's: nothing of the rule is written after it.
    mine = [frame for frame in traceback.extract_tb(refused.value.__traceback__) if frame.filename == __file__]
    assert mine[-1].name == "<lambda>"


@pytest.mark.parametrize(("answer", "says"), [
    ({"declined": "no-library", "detail": "no library for this platform"}, "no library for this platform"),
    ({"fault": "panic", "detail": "index out of bounds", "at": "a.rs:1:1"}, "index out of bounds"),
    ({}, "{}"),
    ({"stdout": '{"judged": true, "output": {"rules": []}}\n', "stderr": "", "exit": 0}, "'rules'"),
], ids=["no library", "a panic", "nothing", "another answer"])
def test_an_engine_that_does_not_answer_takes_no_step(monkeypatch: pytest.MonkeyPatch, answer: dict[str, object], says: str) -> None:
    # Read as one that takes the step, a rule it would refuse is written with no word.
    monkeypatch.setattr(eess_md._runtime.HOOK, "_engine", types.SimpleNamespace(judge=lambda request: json.dumps(answer)))
    with pytest.raises((EngineFault, Refused), match=re.escape(says)):
        docs(c).should().have_section("A")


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


# ---- the package's example ------------------------------------------------------------------------------------------------------------


def test_the_example_the_package_opens_with_is_a_rule(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    lines = [line for line in (eess_md.__doc__ or "").splitlines() if line.startswith("    ")]
    assert lines[-1].endswith(".check()")
    (tmp_path / "docs").mkdir()
    (tmp_path / "docs/a.md").write_text("# A\n\n[b](b.md)\n", encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    example = textwrap.dedent("\n".join(lines))
    with pytest.raises(ArchRuleError, match="b.md"):
        exec(example, {})
    (tmp_path / "docs/b.md").write_text("# B\n", encoding="utf-8")
    exec(example, {})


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


@pytest.mark.parametrize(("write", "says"), [
    # Plan 0686, task 118: what is nearly right is told what to write, in a call that is taken.
    (lambda: corpus(roots=[pathlib.Path("docs")]), r"`roots\[0\]` takes a text, and was given PosixPath: write `str\(…\)` of it"),  # type: ignore[list-item]
    (lambda: corpus(roots=["**"], cwd=pathlib.Path("docs")), r"`cwd` takes a text, and was given PosixPath: write `cwd=str\(…\)`"),  # type: ignore[arg-type]
    (lambda: corpus(roots={"docs/**"}), r"`roots` takes a list, and was given set: write `roots=\[\*…\]`"),  # type: ignore[arg-type]
    (lambda: corpus(roots=(each for each in ["docs/**"])), r"`roots` takes a list, and was given generator: write `roots=\[\*…\]`"),  # type: ignore[arg-type]
    (lambda: docs(corpus_from_text({"a.md": "# A\n"})).should().have_field(label="State", forms=["plain"], one_of=["Done"]),  # type: ignore[arg-type]
     r"`one_of` takes a `Pattern` or a `Vocabulary`, and was given list: write `vocabulary\(c, terms=\[…\]\)`"),
])
def test_a_value_that_is_nearly_right_is_told_what_to_write(write: Callable[[], object], says: str) -> None:
    with pytest.raises(TypeError, match=says):
        write()


def test_what_each_refusal_says_to_write_is_taken_and_a_file_is_waived_by_a_pattern(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    (tmp_path / "docs").mkdir()
    (tmp_path / "docs/index.md").write_text("# Index\n\n[gone](gone.md)\n\nState: Done\n", encoding="utf-8")
    (tmp_path / "docs/other.md").write_text("# Other\n\n[gone](gone.md)\n\nState: Open\n", encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    c = corpus(roots=[*{"docs/**"}], cwd=str(pathlib.Path(".")))
    states = docs(c).should().have_field(label="State", forms=["plain"], one_of=vocabulary(c, terms=["Done"]))
    assert [pathlib.Path(one.file).name for one in states.violations()] == ["other.md"]
    # The form of `excluding()` that waives what is found in one file, as its doc says it.
    resolve = links(c).should().resolve()
    assert [pathlib.Path(one.file).name for one in resolve.violations()] == ["index.md", "other.md"]
    assert [pathlib.Path(one.file).name for one in resolve.excluding(pattern(r"/docs/index\.md$")).violations()] == ["other.md"]
    assert "pattern(r\"/docs/index\\.md$\")" in (inspect.getdoc(type(resolve).excluding) or "")
