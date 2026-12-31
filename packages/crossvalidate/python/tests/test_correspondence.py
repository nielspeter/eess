"""The kernel's own rule in Python, `correspondence()`, and `files()` (plan 1075). Each rule is written in TypeScript too
(`packages/crossvalidate/tests/a-correspondence-in-two-languages.test.ts`), over the same files, and both are held to one file of
answers. A function of the author's that raises, or answers what its place does not take, refuses the rule by name, however it was
to end: nothing it was asked about is passed over for it."""

from __future__ import annotations

import dataclasses
import json
import pathlib
import re
import subprocess
import sys
import unittest
from collections.abc import Callable
from typing import Any

import eess_binding
import eess_gherkin
import eess_md
import pytest
from eess_gherkin import GherkinScenario, features, scenarios
from eess_md import MdDocument, corpus, define_predicate, docs, links, sections
from eess_mermaid import classes, diagram

from eess_crossvalidate import (
    ArchConfigError,
    ArchRuleError,
    CannotJudge,
    CorrespondenceRule,
    ElementInfo,
    FileEntry,
    Receipt,
    SelectionDict,
    correspondence,
    files,
    pattern,
    rules_of,
    silent,
)

REPO = pathlib.Path(__file__).resolve().parents[4]
ROOT = REPO / "packages/crossvalidate/tests/fixtures/a-correspondence"
#: What TypeScript found of each rule, written by its test's rules and held by it: the answers of both languages.
EXPECTED: dict[str, Any] = json.loads((ROOT / "expected.json").read_text(encoding="utf-8"))


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@dataclasses.dataclass(frozen=True)
class Row:
    """A row of an index of the records, as its author would have read it out of a table."""

    number: str
    line: int
    needs: tuple[str, ...] = ()


ROWS = (Row("001", 3, ("002", "003")), Row("002", 4), Row("003", 5))


def rows(elements: tuple[Row, ...] = ROWS) -> SelectionDict[Row]:
    return {"elements": elements, "label": "index row", "identify": lambda row: {"name": row.number, "file": "README.md", "line": row.line}}


def number_of(file: FileEntry) -> str:
    return file.path[4:7]


def named(file: FileEntry) -> ElementInfo:
    return {"name": number_of(file), "file": file.path, "line": 1}


def adrs(glob: str = "adr/*.md") -> SelectionDict[FileEntry]:
    return files(glob=glob, cwd=str(ROOT), label="ADR file", identify=named)


def side[T](of: SelectionDict[T], identify: Callable[[T], Any]) -> SelectionDict[T]:
    """A side as it is, but for how a finding names one of its elements."""
    return {"elements": of["elements"], "label": of["label"], "identify": identify}


def needs(file: FileEntry) -> list[str]:
    """The records a file says it needs: its lines `Needs: 002`."""
    return re.findall(r"^Needs: (\d+)$", pathlib.Path(file.abs_path).read_text(encoding="utf-8"), re.M)


def needed(row: Row) -> list[str]:
    return [*row.needs]


# A side that is what a rule of a dialect selects (`select()`): read as it is called, each element the dialect's own record.


def pages() -> eess_md.Corpus:
    return corpus(roots=["docs/**"], cwd=str(ROOT))


def specs() -> eess_gherkin.FeatureSet:
    return features(roots=["specs/**"], cwd=str(ROOT))


def linked(url: str) -> str:
    """The number of the record a link leads to: `../adr/001-toolchain.md`."""
    found = re.search(r"(\d+)-[^/]*$", url)
    return found[1] if found else url


def class_of(title: str) -> str:
    """A title as a class is named after it: `The toolchain` is `Toolchain`."""
    bare = re.sub(r"^(The|An?) ", "", title)
    return bare[:1].upper() + bare[1:]


RULES: dict[str, Callable[[], CorrespondenceRule[Any, Any]]] = {
    "the-links-of-a-page-and-the-files": lambda: correspondence(
        left=links(pages()).select(label="linked record", identify=lambda link: {"name": linked(link.url), "file": link.doc.rel_path, "line": link.line}),
        right=adrs()).should().be_complete(),
    "the-documents-of-a-corpus-and-the-files": lambda: correspondence(
        left=docs(corpus(roots=["adr/**"], cwd=str(ROOT))).select(label="record", identify=lambda doc: {"name": doc.rel_path, "file": doc.rel_path, "line": 1}),
        right=adrs(), key_by={"left": lambda doc: doc.rel_path, "right": lambda file: file.path}).should().be_complete(),
    "the-sections-of-a-page-and-the-scenarios": lambda: correspondence(
        left=sections(pages()).select(label="section", identify=lambda section: {"name": section.name, "file": section.doc.rel_path, "line": section.line}),
        right=scenarios(specs()).select(label="scenario", identify=lambda scenario: {"name": scenario.title, "file": "specs/records.feature", "line": scenario.line}),
    ).should().be_complete(),
    "the-scenarios-with-a-tag-and-the-classes-of-a-diagram": lambda: correspondence(
        left=scenarios(specs()).that().have_tag("decided").select(label="decided scenario", identify=lambda scenario: {"name": scenario.title}),
        right=classes(diagram(str(ROOT / "records.mmd"))).select(label="class", identify=lambda drawn: {"name": drawn.name, "file": "records.mmd", "line": 1}),
        key_by={"left": lambda scenario: class_of(scenario.title), "right": lambda drawn: drawn.name}).should().be_complete(),
    "complete-both-ways": lambda: correspondence(left=rows(), right=adrs()).should().be_complete(),
    "complete-left-to-right": lambda: correspondence(left=rows(), right=adrs()).should().be_complete(direction="left-to-right"),
    "complete-right-to-left": lambda: correspondence(left=rows(), right=adrs()).be_complete(direction="right-to-left"),
    "keyed-by-one-function": lambda: correspondence(
        left=rows(), right=adrs(), key_by=lambda element: str(int(element.number if isinstance(element, Row) else number_of(element)) % 2)).should().be_complete(),
    "keyed-by-a-function-for-each-side": lambda: correspondence(
        left=rows(), right=adrs(), key_by={"left": lambda row: f"adr/{row.number}", "right": lambda file: file.path[:7]}).should().be_complete(),
    # The first row matches every file with an odd number, which is two of them.
    "matched-by-a-function": lambda: correspondence(
        left=rows(), right=adrs(),
        match_by=lambda row, file: int(number_of(file)) % 2 == 1 if row.number == "001" else row.number == number_of(file)).should().be_complete(),
    "with-what-to-do": lambda: correspondence(left=rows(), right=adrs(), suggest={
        "left": lambda info, right: f"write {right['label']} {info['name']}, beside the {len(right['elements'])} there",
        "right": lambda info, left: f"add {info['name']} to the {left['label']}s"}).should().be_complete(),
    "relations-kept": lambda: correspondence(left=rows(), right=adrs()).should().preserve_relations(left=needed, right=needs),
    "complete-and-relations-kept": lambda: correspondence(left=rows(), right=adrs()).should().be_complete(direction="left-to-right")
    .and_should().preserve_relations(left=needed, right=needs),
    "named-and-explained": lambda: correspondence(left=rows(), right=adrs()).should().be_complete().rule(
        id="adr/index-is-whole", because="the index is how a record is found", suggestion="add the row or the file"),
    "one-waived": lambda: correspondence(left=rows(), right=adrs()).should().be_complete().excluding("003"),
    "two-sides-of-nothing": lambda: correspondence(left=rows(()), right=adrs("adr/9*.md")).should().be_complete(),
    "declared-to-hold-something-and-holding-nothing": lambda: correspondence(left=rows(()), right=adrs("adr/9*.md")).should().be_complete().expect_non_empty(),
    "a-side-read-from-a-folder-of-nothing": lambda: correspondence(left=rows(), right=adrs("empty/*.md")).should().be_complete(),
    "one-element-given-twice": lambda: correspondence(left=rows((*ROWS, ROWS[0])), right=adrs()).should().be_complete(direction="left-to-right"),
}


def in_typescript(text: str | None) -> str | None:
    """What Python is told, as the file of answers writes it: the fixture's folder as `<root>`."""
    return None if text is None else text.replace(str(ROOT), "<root>")


def as_python_is_told(finding: dict[str, Any]) -> dict[str, Any]:
    """A finding of TypeScript's as Python is told it: what the kernel says of a rule's declaration names it as each language writes
    it."""
    def said(text: str | None) -> str | None:
        return None if text is None else text.replace(".expectNonEmpty()", ".expect_non_empty()")
    return {**finding, "message": said(finding["message"]), "suggestion": said(finding["suggestion"])}


def answered(found: Receipt) -> dict[str, Any]:
    return {"examined": found.examined, "findings": [
        {"ruleId": one.rule_id, "element": in_typescript(one.element), "file": in_typescript(one.file), "line": one.line,
         "message": in_typescript(one.message), "because": one.because, "suggestion": in_typescript(one.suggestion)} for one in found]}


# ---- the same answer in both languages ---------------------------------------------------------------------------------------------


def test_every_rule_of_the_two_languages_has_its_answer_in_the_file_and_no_other() -> None:
    assert sorted(EXPECTED) == sorted(RULES)
    # The file is no list of passes: most of its rules find something, and what the two languages say otherwise is in it.
    assert sum(1 for said in EXPECTED.values() if said["findings"]) >= 15
    assert any(".expectNonEmpty()" in one["message"] for said in EXPECTED.values() for one in said["findings"])


@pytest.mark.parametrize("name", sorted(RULES))
def test_a_rule_finds_what_typescript_finds(name: str) -> None:
    found = RULES[name]().violations()
    assert answered(found) == {**EXPECTED[name], "findings": [as_python_is_told(one) for one in EXPECTED[name]["findings"]]}


def test_files_selects_by_path_sorted_and_reads_no_text(tmp_path: pathlib.Path) -> None:
    found = adrs()
    assert [(one.path, one.abs_path) for one in found["elements"]] == [
        (f"adr/{name}", str(ROOT / "adr" / name)) for name in ("001-toolchain.md", "002-engine.md", "004-orphan.md")]
    assert found["label"] == "ADR file" and found["identify"] is named and "source_empty" not in found
    # Several globs, and those left out; from the folder the process stands in where none is named.
    some = files(glob=["adr/001*", "adr/004*", "adr/002*"], ignore=["**/002*"], cwd=str(ROOT), label="ADR file", identify=named)
    assert [one.path for one in some["elements"]] == ["adr/001-toolchain.md", "adr/004-orphan.md"]
    # A folder that holds no file at all loaded nothing, which the correspondence says of the side.
    nothing = files(glob="**/*.md", cwd=str(tmp_path), label="ADR file", identify=named)
    assert nothing["elements"] == [] and nothing.get("source_empty") is True


def test_a_side_read_from_a_folder_that_holds_nothing_is_said_whatever_the_join_found(tmp_path: pathlib.Path) -> None:
    # A side whose source loaded nothing is no empty selection: the kernel says it under the rule where nothing was examined, and
    # beside what was found where something was, and no declaration of emptiness takes it away.
    nothing = files(glob="**/*.md", cwd=str(tmp_path), label="ADR file", identify=named)
    alone = correspondence(left=rows(()), right=nothing).should().be_complete().expect_empty().violations()
    assert alone.examined == 0 and len(alone) == 1 and "loaded zero units" in alone[0].message, [*alone]
    beside = correspondence(left=rows(), right=nothing).should().be_complete().violations()
    assert beside.examined == 3 and [one.rule_id for one in beside].count("emitter/source-empty") == 1 and len(beside) == 4, [*beside]


def test_what_files_is_not_given_is_refused_as_it_is_written() -> None:
    ask: Any = files
    for given in ({"glob": 3}, {"glob": ["a", 3]}, {"glob": "a", "label": 3}, {"glob": "a", "identify": "name"}, {"glob": "a", "cwd": None},
                  {"glob": "a", "ignore": "b"}, {"glob": "a", "cwd": 3}):
        with pytest.raises(TypeError):
            ask(**{"label": "ADR file", "identify": named, **given})


# ---- each function is asked, and of what ---------------------------------------------------------------------------------------------


def test_each_function_is_handed_the_elements_of_its_side() -> None:
    handed: dict[str, list[Any]] = {}

    def noting(name: str, answer: Callable[..., Any]) -> Callable[..., Any]:
        def function(*args: object) -> Any:
            handed.setdefault(name, []).append(args)
            return answer(*args)
        return function

    left = side(rows(), noting("identify left", rows()["identify"]))
    right = side(adrs(), noting("identify right", named))
    found = correspondence(
        left=left, right=right,
        key_by={"left": noting("key left", lambda row: row.number), "right": noting("key right", number_of)},
        suggest={"left": noting("suggest left", lambda info, other: "write it"), "right": noting("suggest right", lambda info, other: "add it")},
    ).should().be_complete().and_should().preserve_relations(left=noting("relations left", needed), right=noting("relations right", needs)).violations()
    assert len(found) == 3
    assert [args for args in handed["key left"]] == [(row,) for row in ROWS]
    assert [file.path for (file,) in handed["key right"]] == ["adr/001-toolchain.md", "adr/002-engine.md", "adr/004-orphan.md"]
    # What `suggest` is handed: what `identify` answered of the element, and the other side as its author gave it.
    [(info, other)] = handed["suggest left"]
    assert info == {"name": "003", "file": "README.md", "line": 5} and other["label"] == "ADR file" and other["identify"] is right["identify"]
    assert [one.path for one in other["elements"]] == [one.path for one in right["elements"]]
    [(info, other)] = handed["suggest right"]
    assert info["name"] == "004" and other["elements"] == [*ROWS]
    # Relations are asked of the elements that have a counterpart, each side's of its own.
    assert {args[0].number for args in handed["relations left"]} == {"001", "002"}
    assert {args[0].path for args in handed["relations right"]} == {"adr/001-toolchain.md", "adr/002-engine.md"}
    assert {*handed} >= {"identify left", "identify right"}


def test_two_elements_are_one_where_typescript_holds_them_as_one() -> None:
    # An element that matched is matched wherever the side holds it again: by being the very object, and a text or a number by
    # what it says, as TypeScript's `Map` holds its keys. Two records that say the same are two elements.
    def unmatched(right: list[Any]) -> int:
        asked: list[object] = []

        def first_pair_alone(left: object, one: object) -> bool:
            asked.append(one)
            return len(asked) == 1

        return len(correspondence(left={"elements": ["a"], "label": "letter", "identify": lambda one: {"name": one}},
                                  right={"elements": right, "label": "index row", "identify": lambda one: {"name": str(one)}},
                                  match_by=first_pair_alone).be_complete(direction="right-to-left").violations())

    again = "".join(["00", "3"])
    assert again is not "003"  # noqa: F632
    assert (unmatched([ROWS[2], ROWS[2]]), unmatched(["003", again]), unmatched([3, 3.0])) == (0, 0, 0)
    assert (unmatched([Row("003", 5), Row("003", 5)]), unmatched([1, True]), unmatched(["3", 3])) == (1, 1, 1)


def test_a_correspondence_with_no_check_is_no_rule() -> None:
    bare: Any = correspondence(left=rows(), right=adrs())
    for terminal in ("check", "warn", "violations"):
        assert not hasattr(bare, terminal) and not hasattr(bare.should(), terminal)
    with pytest.raises(ArchConfigError):
        rules_of([bare])


# ---- what a function does that is no answer -----------------------------------------------------------------------------------------


def good_key(element: Any) -> str:
    return element.number if isinstance(element, Row) else number_of(element)


#: Each place a function of the author's stands in a correspondence: the rule with `function` there, and what a refusal calls it.
PLACES: dict[str, tuple[Callable[[Callable[..., Any]], CorrespondenceRule[Row, FileEntry]], str]] = {
    "identify-left": (lambda function: correspondence(left=side(rows(), function), right=adrs()).be_complete(),
                      "the function given as `identify` of the left side"),
    "identify-right": (lambda function: correspondence(left=rows(), right=side(adrs(), function)).be_complete(),
                       "the function given as `identify` of the right side"),
    "key": (lambda function: correspondence(left=rows(), right=adrs(), key_by=function).be_complete(), "the function given as `key_by`"),
    "key-left": (lambda function: correspondence(left=rows(), right=adrs(), key_by={"left": function, "right": good_key}).be_complete(),
                 "the function given as `key_by` of the left side"),
    "key-right": (lambda function: correspondence(left=rows(), right=adrs(), key_by={"left": good_key, "right": function}).be_complete(),
                  "the function given as `key_by` of the right side"),
    "match": (lambda function: correspondence(left=rows(), right=adrs(), match_by=function).be_complete(), "the function given as `match_by`"),
    "suggest-left": (lambda function: correspondence(left=rows(), right=adrs(), suggest={"left": function}).be_complete(),
                     "the function given as `suggest` of the left side"),
    "suggest-right": (lambda function: correspondence(left=rows(), right=adrs(), suggest={"right": function}).be_complete(),
                      "the function given as `suggest` of the right side"),
    "relations-left": (lambda function: correspondence(left=rows(), right=adrs()).preserve_relations(left=function, right=needs),
                       "the function given as `left` of `preserve_relations()`"),
    "relations-right": (lambda function: correspondence(left=rows(), right=adrs()).preserve_relations(left=needed, right=function),
                        "the function given as `right` of `preserve_relations()`"),
}


def refused(rule: Callable[[], CorrespondenceRule[Any, Any]], reason: str) -> str:
    """What each terminal says of a rule that is refused for `reason`: the same at each, and never a receipt nor a pass."""
    said = []
    for terminal in ("check", "warn", "violations"):
        with pytest.raises(ArchConfigError) as failed:
            getattr(rule(), terminal)()
        assert failed.value.reason == reason, failed.value
        said.append(str(failed.value))
    assert len({*said}) == 1, said
    return said[0]


class Skipped(BaseException):
    """What a test runner's `skip()` raises: no `Exception`."""


def fails(error: BaseException) -> Callable[..., Any]:
    def function(*asked: object) -> Any:
        raise error
    return function


def answers(answer: object) -> Callable[..., Any]:
    def function(*asked: object) -> Any:
        return answer
    return function


@pytest.mark.parametrize("place", sorted(PLACES))
@pytest.mark.parametrize("error", [KeyError("number"), AssertionError("no number"), SystemExit(0), Skipped("not today"), unittest.SkipTest("later"), StopIteration()],
                         ids=lambda error: type(error).__name__)
def test_what_a_function_raises_refuses_the_rule_by_name_at_every_terminal(place: str, error: BaseException) -> None:
    rule, role = PLACES[place]
    said = refused(lambda: rule(fails(error)), "author-function-raised")
    assert f"{role} (`function`) raised " in said and type(error).__name__ in said and "so the rule judged nothing" in said, said
    assert ", asked of " in said and (" side" in said), said


@pytest.mark.parametrize("place", sorted(PLACES))
def test_cannot_judge_is_no_answer_of_a_correspondence(place: str) -> None:
    # The kernel has no finding to make of it for an element of a side, so it is said by name, and no element is passed over.
    rule, role = PLACES[place]
    said = refused(lambda: rule(fails(CannotJudge("its number is computed"))), "cannot-judge-not-taken")
    assert role in said and 'raised CannotJudge("its number is computed")' in said, said


async def awaited(*asked: object) -> Any:
    return "001"


#: What each place takes, and answers of another kind, each of which the kernel would read as something an author did not write: a
#: key that is no text, a name, a pair that does not match, a suggestion left out, or no relations.
OF_ANOTHER_KIND: dict[str, tuple[str, list[object]]] = {
    "identify": ('no dict of a `"name"`, a text', [None, "001", 7, ["001"], {"file": "README.md"}, {"name": 1}, {"name": None},
                                                  {"name": "001", "line": "3"}, {"name": "001", "line": 3.5}, {"name": "001", "line": True},
                                                  {"name": "001", "file": 3}, {"name": "001", "path": "README.md"}, {"name": "001", "file": None}]),
    "key": ("no text", [None, 1, True, ["001"], {"name": "001"}, b"001", object()]),
    "match": ("no answer of `True` or `False`", [None, 1, 0, "yes", "", [], [True]]),
    "suggest": ("no text", [None, 3, ["add it"], {"name": "add it"}]),
    "relations": ("no list of texts", [None, "002", [2], ["002", None], {"002": True}, 2, [["002"]]]),
}


@pytest.mark.parametrize("place", sorted(PLACES))
def test_an_answer_of_another_kind_refuses_the_rule_and_passes_no_element_over(place: str) -> None:
    rule, role = PLACES[place]
    lacking, given = OF_ANOTHER_KIND[place.split("-")[0]]
    for answer in given:
        said = refused(lambda answer=answer: rule(answers(answer)), "author-function-answered-no-data")  # type: ignore[misc]
        assert role in said and lacking in said and ", asked of " in said, (answer, said)
    said = refused(lambda: rule(awaited), "author-function-answered-no-data")
    assert "a coroutine, for it is an `async def`" in said and "(`awaited`)" in said, said


def test_one_wrong_answer_among_right_ones_refuses_the_rule() -> None:
    def identify(row: Row) -> Any:
        return None if row.number == "003" else {"name": row.number}

    said = refused(lambda: correspondence(left=side(rows(), identify), right=adrs()).be_complete(), "author-function-answered-no-data")
    assert "Row(number='003'" in said and "of the left side" in said and "(`identify`)" in said, said

    def key(element: Any) -> Any:
        if isinstance(element, FileEntry) and element.path.startswith("adr/004"):
            raise LookupError("no number")
        return good_key(element)

    said = refused(lambda: correspondence(left=rows(), right=adrs(), key_by=key).be_complete(), "author-function-raised")
    assert "FileEntry(path='adr/004-orphan.md'" in said and "of the right side" in said, said


def test_what_it_raised_is_the_cause_and_the_rule_is_named_by_its_id() -> None:
    error = unittest.SkipTest("later")
    with pytest.raises(ArchConfigError) as failed:
        correspondence(left=rows(), right=adrs(), key_by=fails(error)).be_complete().rule(id="adr/index-is-whole").check()
    assert failed.value.__cause__ is error and failed.value.subject == "adr/index-is-whole"
    with pytest.raises(ArchConfigError) as failed:
        correspondence(left=rows(), right=adrs(), key_by=fails(error)).be_complete().check()
    assert failed.value.subject == "unnamed"


def test_a_tuple_and_a_text_of_another_class_are_what_they_hold() -> None:
    class Number(str):
        def __str__(self) -> str:
            return "999"

    relations: Any = correspondence(left=rows(), right=adrs(), key_by=lambda element: Number(good_key(element))).should().preserve_relations
    found = relations(left=lambda row: row.needs, right=lambda file: tuple(needs(file))).violations()
    assert [one.message for one in found] == [one["message"] for one in EXPECTED["relations-kept"]["findings"]]


def test_what_is_no_function_or_no_selection_is_refused_as_it_is_written() -> None:
    ask: Any = correspondence
    for given in ({"key_by": "number"}, {"key_by": None}, {"match_by": True}, {"suggest": lambda info, other: "x"}, {"suggest": {"both": answers("x")}},
                  {"key_by": {"left": good_key}}, {"left": [*ROWS]}, {"left": {"elements": ROWS, "label": "index row"}},
                  {"left": {**rows(), "identify": "number"}}, {"left": {**rows(), "labell": "x"}}, {"right": None}):
        with pytest.raises((TypeError, ValueError, ArchConfigError)):
            ask(**{"left": rows(), "right": adrs(), **given})
    with pytest.raises(TypeError):
        ask(rows(), adrs())
    checks: Any = correspondence(left=rows(), right=adrs())
    calls: list[Callable[[], object]] = [
        lambda: checks.be_complete(direction="up"), lambda: checks.be_complete("both"), lambda: checks.preserve_relations(left=needed),
        lambda: checks.preserve_relations(left="needs", right=needs)]
    for call in calls:
        with pytest.raises((TypeError, ValueError, ArchConfigError)):
            call()


# ---- a side that a rule selects ----------------------------------------------------------------------------------------------------


def test_select_hands_back_what_the_filters_admit_as_the_dialects_own_records() -> None:
    def named(doc: MdDocument) -> ElementInfo:
        return {"name": doc.rel_path}

    whole = docs(pages()).select(label="page", identify=named)
    assert [(type(one), one.rel_path) for one in whole["elements"]] == [(MdDocument, "docs/index.md")]
    assert whole["label"] == "page" and whole["identify"] is named and "source_empty" not in whole
    # A filter of eess's own and one of the author's are both asked, as a rule asks them; no condition is read, for there is none.
    asked: list[str] = []

    def has_a_plan(scenario: GherkinScenario) -> bool:
        asked.append(scenario.title)
        return "plan" in scenario.title

    some = scenarios(specs()).that().satisfy(define_predicate("is about the plan", has_a_plan)).select(label="scenario", identify=lambda one: {"name": one.title})
    assert [one.title for one in some["elements"]] == ["The plan"] and asked == ["The toolchain", "The engine", "The plan"]
    assert [one.title for one in scenarios(specs()).that().have_tag("decided").select(label="scenario", identify=lambda one: {"name": one.title})["elements"]] == ["The toolchain"]
    assert [one.name for one in classes(diagram(str(ROOT / "records.mmd"))).select(label="class", identify=lambda one: {"name": one.name})["elements"]] == [
        "Toolchain", "Engine", "Orphan"]
    # The selection is read as `select()` is called, and a chain selects again each time it is asked.
    filters = sections(pages()).that()
    assert [one.name for one in filters.select(label="section", identify=lambda one: {"name": one.name})["elements"]] == [
        "Records", "The toolchain", "The engine", "An orphan"]


def test_a_source_that_loaded_nothing_is_said_of_the_side_it_selects(tmp_path: pathlib.Path) -> None:
    nothing = docs(corpus(roots=["docs/**"], cwd=str(tmp_path))).select(label="page", identify=lambda doc: {"name": doc.rel_path})
    assert nothing["elements"] == [] and nothing.get("source_empty") is True
    none = scenarios(features(roots=["specs/**"], cwd=str(tmp_path))).select(label="scenario", identify=lambda one: {"name": one.title})
    assert none["elements"] == [] and none.get("source_empty") is True
    found = correspondence(left=rows(), right=nothing).should().be_complete().violations()
    assert [one.rule_id for one in found].count("emitter/source-empty") == 1 and found.examined == 3


@pytest.mark.parametrize("error", [KeyError("title"), SystemExit(0), Skipped("not today")], ids=lambda error: type(error).__name__)
def test_a_filter_of_the_authors_that_raises_refuses_the_selection_by_name(error: BaseException) -> None:
    # A side must not be short in silence: what a filter raises, or answers that is neither True nor False, ends `select()`.
    selects: list[Callable[[Callable[..., Any]], object]] = [
        lambda function: docs(pages()).that().satisfy(define_predicate("is mine", function)).select(label="page", identify=lambda doc: {"name": doc.rel_path}),
        lambda function: scenarios(specs()).that().satisfy(define_predicate("is mine", function)).select(label="scenario", identify=lambda one: {"name": one.title}),
        lambda function: classes(diagram(str(ROOT / "records.mmd"))).that().satisfy(define_predicate("is mine", function)).select(label="class", identify=lambda one: {"name": one.name}),
    ]
    for select in selects:
        with pytest.raises(ArchConfigError) as failed:
            select(fails(error))
        assert failed.value.reason == "author-function-raised" and 'the predicate "is mine"' in str(failed.value) and failed.value.subject == "select()", failed.value
        with pytest.raises(ArchConfigError) as failed:
            select(answers("yes"))
        assert failed.value.reason == "author-function-answered-no-bool", failed.value


def test_a_filter_that_cannot_judge_an_element_refuses_the_selection() -> None:
    # Where a rule would report the element as its own finding, a selection has no finding to make: it is refused, never left out.
    def cannot(one: object) -> bool:
        raise CannotJudge("its title is computed")

    selects: list[Callable[[], object]] = [
        lambda: docs(pages()).that().satisfy(define_predicate("is mine", cannot)).select(label="page", identify=lambda doc: {"name": doc.rel_path}),
        lambda: scenarios(specs()).that().satisfy(define_predicate("is mine", cannot)).select(label="scenario", identify=lambda one: {"name": one.title}),
        lambda: classes(diagram(str(ROOT / "records.mmd"))).that().satisfy(define_predicate("is mine", cannot)).select(label="class", identify=lambda one: {"name": one.name}),
    ]
    for select in selects:
        with pytest.raises(ArchConfigError, match="its title is computed"):
            select()


def test_what_select_is_not_given_is_refused_as_it_is_written() -> None:
    chain: Any = docs(pages())
    for given in ({"label": 3, "identify": len}, {"label": "page", "identify": "name"}, {"label": "page"}, {"identify": len}, {"label": None, "identify": len}):
        with pytest.raises((TypeError, ValueError, ArchConfigError)):
            chain.select(**given)
    with pytest.raises(TypeError):
        chain.select("page", len)
    # A selection is of the filters: a chain that has gone on to its conditions has none.
    assert not hasattr(chain.should(), "select") and not hasattr(chain.should().have_section("Records"), "select")


# ---- as an author meets it ---------------------------------------------------------------------------------------------------------


def test_a_failing_rule_raises_what_it_found_and_a_passing_one_returns() -> None:
    rule = correspondence(left=rows(), right=adrs()).should().be_complete().rule(id="adr/index-is-whole", because="the index is how a record is found")
    with pytest.raises(ArchRuleError, match='index row "003" has no matching ADR file') as failed:
        rule.check()
    assert [one.rule_id for one in failed.value.violations] == ["adr/index-is-whole"] * 2 and "the index is how a record is found" in str(failed.value)
    held = correspondence(left=rows(ROWS[:2]), right=adrs("adr/00[12]*.md")).should().be_complete()
    held.check()
    assert held.violations() == [] and held.violations().examined == 4


def test_what_a_rule_excludes_is_waived_and_what_waives_nothing_is_said() -> None:
    rule = correspondence(left=rows(), right=adrs()).should().be_complete()
    waived = rule.excluding("003", pattern(r"^adr/004")).expect_all_excluded()
    assert waived.violations() == []
    waived.check()
    # Every finding waived without the declaration is a finding of its own, and so is an exclusion that waives nothing.
    with pytest.raises(ArchRuleError):
        rule.excluding("003", pattern(r"^adr/004")).check()
    left, unused = rule.excluding("003", "no such element").violations()
    assert left.element != unused.element == '"no such element"' and unused.message.startswith("This exclusion excludes nothing: ")
    assert len(rule.excluding("003", silent("no such element", "only one of the corpora has it")).violations()) == 1


def test_a_rule_keeps_the_elements_it_was_given_and_a_chain_starts_several() -> None:
    held = [*ROWS]
    side: SelectionDict[Row] = {**rows(), "elements": held}
    checks = correspondence(left=side, right=adrs()).should()
    whole, one_way = checks.be_complete(), checks.be_complete(direction="right-to-left")
    held.clear()
    assert (len(whole.violations()), len(one_way.violations())) == (2, 1)
    assert whole.plan()["chain"][0]["name"] == "correspondence" and repr(whole).startswith("CorrespondenceRule(")


RULE_FILE = '''\
from eess_crossvalidate import correspondence, files

ROWS = ["001", "002"{more}]


def number(file):
    {body}


adrs = files(glob="adr/*.md", label="ADR file", identify=lambda file: {{"name": number(file), "file": file.path, "line": 1}})
rows = {{"elements": ROWS, "label": "index row", "identify": lambda row: {{"name": row, "file": "README.md", "line": 1}}}}
RULES = [correspondence(left=rows, right=adrs).should().be_complete(direction="left-to-right").rule(id="adr/index-is-whole")]
'''


@pytest.mark.parametrize(("more", "body", "code", "says"), [
    ("", "return file.path[4:7]", 0, "1 rule"),
    (', "003"', "return file.path[4:7]", 1, 'index row "003" has no matching ADR file'),
    ("", 'raise KeyError("number")', 1, "the function given as `identify` of the right side (the lambda at rules.py:10) raised KeyError: 'number' (at rules.py:7)"),
    ("", "return 1", 1, 'answered {\'file\': \'adr/001-toolchain.md\', \'line\': 1, \'name\': 1} (dict), which is no dict of a `"name"`, a text'),
    ("", "raise SystemExit(0)", 1, "the function given as `identify` of the right side (the lambda at rules.py:10) raised SystemExit"),
])
def test_eess_check_judges_a_rule_file_and_fails_one_whose_function_judged_nothing(more: str, body: str, code: int, says: str, tmp_path: pathlib.Path) -> None:
    (tmp_path / "adr").mkdir()
    for each in (ROOT / "adr").iterdir():
        (tmp_path / "adr" / each.name).write_text(each.read_text(encoding="utf-8"), encoding="utf-8")
    (tmp_path / "rules.py").write_text(RULE_FILE.format(more=more, body=body), encoding="utf-8")
    done = subprocess.run([sys.executable, "-m", "eess", "check", "rules.py", "--format", "terminal"], cwd=tmp_path, capture_output=True, text=True, check=False)
    assert (done.returncode != 0) == bool(code) and says in done.stdout + done.stderr, done


def test_eess_check_fails_a_rule_whose_match_answers_no_flag(tmp_path: pathlib.Path) -> None:
    # The one answer the kernel read in silence until it refused it too (bug 1076 in this repository's records): `"yes"` was no
    # match to it, so a rule of relations alone compared nothing and passed. Through the command line too, it is refused, and
    # by the function's name, for this host's check comes first.
    (tmp_path / "rules.py").write_text(
        "from eess_crossvalidate import correspondence\n\n"
        'side = {"elements": ["a"], "label": "letter", "identify": lambda one: {"name": one}}\n'
        'RULES = [correspondence(left=side, right=side, match_by=lambda left, right: "yes")'
        '.should().preserve_relations(left=lambda one: ["x"], right=lambda one: []).rule(id="letters/related")]\n', encoding="utf-8")
    done = subprocess.run([sys.executable, "-m", "eess", "check", "rules.py", "--format", "terminal"], cwd=tmp_path, capture_output=True, text=True, check=False)
    said = done.stdout + done.stderr
    assert done.returncode != 0 and "the function given as `match_by` (the lambda at rules.py:4) answered 'yes' (str), which is no answer of `True` or `False`" in said, done
    assert "letters/related" in said and "0 failing" not in said, done


def test_eess_check_says_how_many_each_side_holds(tmp_path: pathlib.Path) -> None:
    # Asked one direction, that the other side has fallen is no finding, and a sum of both would not show it (plan 1285).
    (tmp_path / "a.md").write_text("# A\n\nSee [b](b.md).\n", encoding="utf-8")
    (tmp_path / "b.md").write_text("# B\n", encoding="utf-8")
    (tmp_path / "rules.py").write_text(
        "from eess_crossvalidate import correspondence\nfrom eess_md import corpus, docs, links\n\n"
        'def side(label, elements):\n    return {"elements": elements, "label": label, "identify": lambda one: {"name": one}}\n\n'
        'c = corpus(roots=["*.md"])\n'
        'RULES = [correspondence(left=side("index row", ["1"]), right=side("ADR file", ["1", "2", "3"])).should()'
        '.be_complete(direction="left-to-right").rule(id="adr/index"),\n'
        '         docs(c).that().reside_in_file("a.md").should().have_section("A").rule(id="docs/a"),\n'
        '         links(c).should().resolve().rule(id="docs/links")]\n', encoding="utf-8")
    ran = [subprocess.run([sys.executable, "-m", "eess", "check", "rules.py", "--format", form], cwd=tmp_path, capture_output=True, text=True, check=False)
           for form in ("terminal", "json")]
    assert [done.returncode for done in ran] == [0, 0], ran
    assert ("  what each rule looked at:\n    1 of 2 documents: `docs/a`\n    1 of 1 links: `docs/links`\n"
            "    index row (1) and ADR file (3): `adr/index`\n") in ran[0].stderr, ran[0].stderr
    entries = {rule["ruleId"]: rule for rule in json.loads(ran[1].stdout)["rules"]}
    assert entries["adr/index"] == {"rule": "correspondence", "ruleId": "adr/index", "examined": 1, "unit": "subjects",
                                    "sides": [{"label": "index row", "count": 1}, {"label": "ADR file", "count": 3}]}
