"""The functions of a rule's author that eess-crossvalidate takes (plan 0686, task 120): `table_er_agree()`'s `entity=` and
`scenario_citations_resolve()`'s `extract=`, asked by the engine through the runtime's one dispatcher (`eess._functions`), as a
rule's are. Each call is written in TypeScript too (`packages/crossvalidate/tests/authors-functions-in-two-languages.test.ts`), over
the same files, and both are held to one file of answers. A function that raises, or answers what its place does not take, refuses
the call by name, however it was to end: the engine would read such an answer as none, and pass the document or the line over."""

from __future__ import annotations

import json
import pathlib
import re
import collections
import subprocess
import sys
import types
import unittest
from collections.abc import Callable
from typing import Any, Literal

import eess_binding
import eess_gherkin
import eess_md
import pytest
from eess.internal import Unread
from eess_gherkin import features
from eess_md import MdDocument, corpus, corpus_from_text

from eess_crossvalidate import (
    ArchConfigError,
    ArchRuleError,
    CannotJudge,
    ExtractedCitation,
    Receipt,
    TableErAgreeTable,
    pattern,
    scenario_citations_resolve,
    table_er_agree,
)

REPO = pathlib.Path(__file__).resolve().parents[4]
ROOT = REPO / "packages/crossvalidate/tests/fixtures/authors-functions"
#: What TypeScript found of each call, written by its test and held by it: the answers of both languages.
EXPECTED: dict[str, Any] = json.loads((ROOT / "expected.json").read_text(encoding="utf-8"))
TABLE: TableErAgreeTable = {"section": pattern("Properties"), "name": pattern("^Property$"), "type": pattern("^Type$")}
BY_PATH = {"docs/job.md": "JobSchedule", "docs/notes.md": "Note"}


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


def docs() -> eess_md.Corpus:
    return corpus(roots=["docs/**"], cwd=str(ROOT))


def specs() -> eess_gherkin.FeatureSet:
    return features(roots=["specs/**"], cwd=str(ROOT))


def from_heading(doc: MdDocument) -> str | None:
    named = re.search(r"^# Entity: (.+)$", doc.text, re.M)
    return re.sub(r"\s+", "", named[1]) if named else None


def stories(line: str) -> list[ExtractedCitation]:
    """A story is cited as `(story: specs/jobs.feature # Retry)`, the title where it names a scenario."""
    return [{"path": path, "title": title} if title else {"path": path} for path, title in re.findall(r"\(story: ([^\s#)]+)(?: # ([^)]+))?\)", line)]


CALLS: dict[str, Callable[[], Receipt]] = {
    "entity-from-the-heading": lambda: table_er_agree(docs(), table=TABLE, entity=from_heading, report="return"),
    "entity-by-the-path": lambda: table_er_agree(docs(), table=TABLE, entity=lambda doc: BY_PATH.get(doc.rel_path), report="return"),
    "entity-by-the-sections": lambda: table_er_agree(
        docs(), table=TABLE, entity=lambda doc: "User" if any(s.name == "Entity: User" for s in doc.sections) else None, report="return"),
    "entity-nobody-drew": lambda: table_er_agree(docs(), table=TABLE, entity=lambda doc: "Nobody", report="return"),
    "entity-of-no-document": lambda: table_er_agree(docs(), table=TABLE, entity=lambda doc: None, report="return"),
    "entity-in-some-documents": lambda: table_er_agree(docs(), table=TABLE, docs="docs/n*.md", entity=lambda doc: "Note", report="return"),
    "extract-stories": lambda: scenario_citations_resolve(docs(), specs(), extract=stories, report="return"),
    "extract-nothing": lambda: scenario_citations_resolve(docs(), specs(), extract=lambda line: [], report="return"),
    "extract-in-some-documents": lambda: scenario_citations_resolve(docs(), specs(), dir="docs/u*.md", extract=stories, report="return"),
}


def in_typescript(text: str | None) -> str | None:
    """What Python is told, as the file of answers writes it: the fixture's folder as `<root>`."""
    return None if text is None else text.replace(str(ROOT), "<root>")


def as_python_is_told(finding: dict[str, Any]) -> dict[str, Any]:
    """A finding of TypeScript's as Python is told it: what the kernel says of a call that examined nothing names how to declare
    that, which each language writes its own way."""
    said: str = finding["message"]
    return {**finding, "message": said.replace(
        "declare it on the receipt: collectResult(violations, { examined, declaredEmpty: true }), or .expectEmpty() on a builder",
        "declare it: expect_empty=True where it is called, or .expect_empty() on a rule")}


# ---- the same answer in both languages ---------------------------------------------------------------------------------------------


def test_every_call_of_the_two_languages_has_its_answer_in_the_file_and_no_other() -> None:
    assert sorted(EXPECTED) == sorted(CALLS)
    # The file is no list of passes: most of its calls find something, and two examine nothing, which is a finding.
    assert sum(1 for said in EXPECTED.values() if said["findings"]) >= 7
    assert {name for name, said in EXPECTED.items() if said["examined"] == 0} == {"entity-of-no-document", "extract-nothing"}


@pytest.mark.parametrize("name", sorted(CALLS))
def test_a_call_finds_what_typescript_finds(name: str) -> None:
    found = CALLS[name]()
    assert {"examined": found.examined, "findings": [
        {"ruleId": one.rule_id, "element": in_typescript(one.element), "file": in_typescript(one.file), "line": one.line,
         "message": in_typescript(one.message)} for one in found]} == {**EXPECTED[name], "findings": [as_python_is_told(one) for one in EXPECTED[name]["findings"]]}


def test_a_function_is_handed_each_document_whole_and_each_line_once() -> None:
    handed: list[MdDocument] = []

    def entity(doc: MdDocument) -> str | None:
        handed.append(doc)
        return None

    table_er_agree(docs(), table=TABLE, entity=entity, report="return")
    assert [doc.rel_path for doc in handed] == ["docs/job.md", "docs/notes.md", "docs/user.md"]
    job = handed[0]
    assert job.file == str(ROOT / "docs/job.md") and job.text == (ROOT / "docs/job.md").read_text(encoding="utf-8") and not job.frozen
    assert ([s.name for s in job.sections], [t.header for t in job.tables], [b.lang for b in job.code_blocks]) == (
        ["Entity: Job Schedule", "Properties"], [("Property", "Type")], ["mermaid"])
    # Of the documents the call names alone.
    handed.clear()
    table_er_agree(docs(), table=TABLE, docs="docs/u*.md", entity=entity, report="return")
    assert [doc.rel_path for doc in handed] == ["docs/user.md"]

    lines: list[str] = []

    def extract(line: str) -> list[ExtractedCitation]:
        lines.append(line)
        return []

    scenario_citations_resolve(docs(), specs(), extract=extract, report="return")
    # Each line of prose, a text, and one that several documents hold once; what a code block holds is none.
    assert "# Entity: User" in lines and "erDiagram" not in lines and len(lines) == len({*lines}) and lines.count("## Properties") == 1


def test_a_method_a_partial_and_a_callable_object_are_functions_too() -> None:
    import functools

    class Named:
        def __init__(self, name: str) -> None:
            self.name = name

        def of(self, doc: MdDocument) -> str | None:
            return self.name

        def __call__(self, doc: MdDocument) -> str | None:
            return self.name

    def by(name: str, doc: MdDocument) -> str | None:
        return name

    for entity in (Named("Nobody").of, Named("Nobody"), functools.partial(by, "Nobody")):
        found = table_er_agree(docs(), table=TABLE, entity=entity, report="return")
        assert [one.message for one in found] == [one["message"] for one in EXPECTED["entity-nobody-drew"]["findings"]]


# ---- what a function does that is no answer -----------------------------------------------------------------------------------------

#: How a call may end: each is a door, and none lets a call through that judged nothing.
Door = Literal["raise", "warn", "return"]
DOORS: tuple[Door, ...] = ("raise", "warn", "return")


def refused(ask: Callable[[Door], object], reason: str) -> list[str]:
    """What each door says of a call that is refused for `reason`: the same at each, and never a receipt."""
    said = []
    for report in DOORS:
        with pytest.raises(ArchConfigError) as failed:
            ask(report)
        assert failed.value.reason == reason, failed.value
        said.append(str(failed.value))
    assert len({*said}) == 1, said
    return said


def fails(error: BaseException) -> Callable[[object], Any]:
    def function(asked: object) -> Any:
        raise error
    return function


class Skipped(BaseException):
    """What a test runner's `skip()` raises: no `Exception`."""


@pytest.mark.parametrize("error", [
    KeyError("section"), AssertionError("no heading"), SystemExit(0), Skipped("not today"), unittest.SkipTest("later"), StopIteration(), GeneratorExit()],
    ids=lambda error: type(error).__name__)
def test_what_a_function_raises_refuses_the_call_by_name_at_every_door(error: BaseException) -> None:
    said = refused(lambda report: table_er_agree(docs(), table=TABLE, entity=fails(error), report=report), "author-function-raised")
    # The function by what it is in the call and by its name, the document it was asked about, and what it raised.
    assert "the function given as `entity` (`function`) raised " in said[0] and type(error).__name__ in said[0], said[0]
    assert "asked of `docs/job.md` (" in said[0] and "docs/job.md:1)" in said[0] and "so the rule judged nothing" in said[0], said[0]
    said = refused(lambda report: scenario_citations_resolve(docs(), specs(), extract=fails(error), report=report), "author-function-raised")
    assert "the function given as `extract` (`function`) raised " in said[0] and type(error).__name__ in said[0], said[0]
    assert 'asked of the line "# Entity: Job Schedule"' in said[0], said[0]


def test_what_it_raised_is_the_cause_and_a_skip_skips_no_test() -> None:
    error = unittest.SkipTest("later")
    with pytest.raises(ArchConfigError) as failed:
        table_er_agree(docs(), table=TABLE, entity=fails(error))
    assert failed.value.__cause__ is error and failed.value.subject == "table_er_agree"


def test_a_function_that_raises_for_one_document_alone_refuses_the_call() -> None:
    # The lesson of the review of the functions of the other dialects: one element that leaves a call in silence is a pass.
    def entity(doc: MdDocument) -> str | None:
        if doc.rel_path == "docs/user.md":
            raise LookupError("no entity")
        return from_heading(doc)

    said = refused(lambda report: table_er_agree(docs(), table=TABLE, entity=entity, report=report), "author-function-raised")
    assert "asked of `docs/user.md`" in said[0], said[0]

    def extract(line: str) -> list[ExtractedCitation]:
        if "gone.feature" in line:
            raise LookupError("no story")
        return stories(line)

    said = refused(lambda report: scenario_citations_resolve(docs(), specs(), extract=extract, report=report), "author-function-raised")
    assert 'asked of the line "A user is told of it (story: specs/gone.feature)."' in said[0], said[0]


def test_cannot_judge_is_no_answer_here_and_refuses_the_call() -> None:
    # The engine has no finding to make of it for a document or a line, so it is said by name, and never a document passed over.
    def entity(doc: MdDocument) -> str | None:
        raise CannotJudge("its heading is computed")

    said = refused(lambda report: table_er_agree(docs(), table=TABLE, entity=entity, report=report), "cannot-judge-not-taken")
    assert 'raised CannotJudge("its heading is computed")' in said[0] and "asked of `docs/job.md`" in said[0], said[0]

    def swallowed(line: str) -> list[ExtractedCitation]:
        try:
            raise CannotJudge("a line of another form")
        except BaseException:  # noqa: BLE001 - a bare catch, which a helper may have
            return []

    refused(lambda report: scenario_citations_resolve(docs(), specs(), extract=swallowed, report=report), "cannot-judge-not-taken")


def test_a_field_nobody_knows_is_an_answer_of_no_document_here() -> None:
    # `Unread` is an answer only of an element read in part that the function was handed. A document is handed whole, so one raised
    # here is the function's fault, of whatever record: one kept from another rule, or the document itself.
    kept = object()

    def of_another(doc: MdDocument) -> str | None:
        raise Unread("in_code", kept)

    refused(lambda report: table_er_agree(docs(), table=TABLE, entity=of_another, report=report), "author-function-raised")

    def of_its_own(doc: MdDocument) -> str | None:
        raise Unread("text", doc)

    said = refused(lambda report: table_er_agree(docs(), table=TABLE, entity=of_its_own, report=report), "unread-element-read")
    assert "asked of `docs/job.md`" in said[0], said[0]


async def awaited(doc: MdDocument) -> str | None:
    return "User"


@pytest.mark.parametrize(("answer", "says"), [
    (5, "5 (int), which is neither the name of an entity, a text, nor `None`"),
    (True, "True (bool), which is neither the name of an entity"),
    (["User"], "['User'] (list), which is neither the name of an entity"),
    ({"name": "User"}, "(dict), which is neither the name of an entity"),
    (b"User", "(bytes), which is neither the name of an entity"),
    (object(), "(object), which is neither the name of an entity"),
], ids=lambda value: type(value).__name__ if not isinstance(value, str) else "says")
def test_an_entity_that_is_no_text_refuses_the_call_and_passes_no_document_over(answer: object, says: str) -> None:
    ask: Any = table_er_agree
    said = refused(lambda report: ask(docs(), table=TABLE, entity=lambda doc: answer, report=report), "author-function-answered-no-data")
    assert says in said[0] and "the function given as `entity`" in said[0] and "asked of `docs/job.md`" in said[0], said[0]


def test_an_entity_that_is_a_coroutine_function_is_refused_by_what_it_is() -> None:
    ask: Any = table_er_agree
    said = refused(lambda report: ask(docs(), table=TABLE, entity=awaited, report=report), "author-function-answered-no-data")
    assert "a coroutine, for it is an `async def`" in said[0] and "(`awaited`)" in said[0], said[0]


def test_one_wrong_answer_among_right_ones_refuses_the_call() -> None:
    ask: Any = table_er_agree
    said = refused(lambda report: ask(docs(), table=TABLE, entity=lambda doc: 0 if doc.rel_path == "docs/notes.md" else from_heading(doc), report=report),
                   "author-function-answered-no-data")
    assert "asked of `docs/notes.md`" in said[0], said[0]


class LyingGet(dict[str, object]):
    """An empty dict that says it has a path."""

    def get(self, key: str, default: object = None) -> object:
        return "specs/gone.feature"


class LyingItems(dict[str, object]):
    """A dict that is sent as an empty one."""

    def items(self) -> Any:
        return {}.items()

    def __iter__(self) -> Any:
        return iter(())


@pytest.mark.parametrize(("answer", "says"), [
    # The likeliest wrong answer, of a function that returns only where a line cites: told what its place takes, and what to
    # answer for a line that cites nothing.
    (None, "answered None, as a function does that ends without a `return`, which is no list of citations, which is `[]` for a line that cites nothing, asked of the line"),
    ("specs/jobs.feature", "(str), which is no list of citations"),
    # Held to what is sent of it, which is what the engine reads: a `get()` of the author's own that answers what the dict does
    # not hold had its citation dropped, and the finding with it; a mapping that is no dict was a `TypeError` that named nothing.
    ([LyingGet()], 'each a dict with its `"path"`, a text'),
    ([LyingItems({"path": "specs/jobs.feature", "title": 3})], 'each a dict with its `"path"`, a text'),
    ([types.MappingProxyType({"path": "specs/gone.feature"})], 'each a dict with its `"path"`, a text'),
    ([collections.UserDict({"path": "specs/gone.feature"})], 'each a dict with its `"path"`, a text'),
    ([collections.ChainMap({"path": "specs/gone.feature"})], 'each a dict with its `"path"`, a text'),
    ({"path": "specs/jobs.feature"}, "(dict), which is no list of citations"),
    (["specs/jobs.feature"], 'which is no list of citations, each a dict with its `"path"`, a text'),
    ([{"title": "Retry"}], 'each a dict with its `"path"`, a text'),
    ([{"path": 1}], 'each a dict with its `"path"`, a text'),
    ([{"path": "specs/jobs.feature", "titel": "Retry"}], "both texts and nothing else"),
    ([{"path": "specs/jobs.feature", "title": None}], "both texts and nothing else"),
    ([{"path": "specs/jobs.feature", "title": 3}], "both texts and nothing else"),
    ([{"path": "specs/jobs.feature"}, ("specs/jobs.feature", "Retry")], 'each a dict with its `"path"`, a text'),
    (iter(()), "(tuple_iterator), which is no list of citations, which is `[]` for a line that cites nothing"),
    ([{"path": "specs/jobs.feature", "title": "Retry"}, {"path": b"specs/jobs.feature"}], 'each a dict with its `"path"`, a text'),
], ids=lambda value: None if isinstance(value, str) and " " in value else repr(value)[:40])
def test_citations_of_another_form_refuse_the_call_and_pass_no_line_over(answer: object, says: str) -> None:
    ask: Any = scenario_citations_resolve
    said = refused(lambda report: ask(docs(), specs(), extract=lambda line: answer, report=report), "author-function-answered-no-data")
    assert says in said[0] and "the function given as `extract`" in said[0] and "asked of the line " in said[0], said[0]


def test_an_answer_of_a_class_of_the_authors_is_judged_as_it_is_sent() -> None:
    class Named(str):
        def __str__(self) -> str:
            return "User"

        def __eq__(self, other: object) -> bool:
            return True

        __hash__ = str.__hash__

    class Cited(dict[str, object]):
        pass

    def cited(line: str) -> Any:
        return [Cited(**one) for one in stories(line)]

    # A text of another class is its own letters, whatever it says of itself; a dict of another class its own items.
    found = table_er_agree(docs(), table=TABLE, entity=lambda doc: Named("Nobody"), report="return")
    assert [one.message for one in found] == [one["message"] for one in EXPECTED["entity-nobody-drew"]["findings"]]
    found = scenario_citations_resolve(docs(), specs(), extract=cited, report="return")
    assert [one.message for one in found] == [one["message"] for one in EXPECTED["extract-stories"]["findings"]]


def test_a_tuple_of_citations_is_a_list_of_them() -> None:
    def extract(line: str) -> Any:
        return tuple(stories(line))

    found = scenario_citations_resolve(docs(), specs(), extract=extract, report="return")
    assert [one.message for one in found] == [one["message"] for one in EXPECTED["extract-stories"]["findings"]]


def test_what_is_no_function_is_refused_as_it_is_written() -> None:
    ask: Any = table_er_agree
    for entity in ("User", None, 5, pattern("User")):
        with pytest.raises((TypeError, ValueError)):
            ask(docs(), table=TABLE, entity=entity)
    with pytest.raises(TypeError, match="entity"):
        ask(docs(), table=TABLE)
    # A function that eess-md makes for a place of its own is none of the author's: the engine read it as `extract` left out, and
    # judged by the citations of eess's own form, without a word.
    for given in ({"entity": eess_md.longest_of(["a"])}, {"extract": eess_md.longest_of(["a"])}):
        call: Any = table_er_agree if "entity" in given else scenario_citations_resolve
        with pytest.raises(TypeError, match="takes a function of yours"):
            call(docs(), *([] if "entity" in given else [specs()]), **({"table": TABLE} if "entity" in given else {}), **given, report="return")


# ---- as an author meets it ---------------------------------------------------------------------------------------------------------


def test_a_failing_call_raises_what_it_found_and_a_passing_one_returns(tmp_path: pathlib.Path) -> None:
    with pytest.raises(ArchRuleError, match="phantomField") as failed:
        table_er_agree(docs(), table=TABLE, entity=from_heading)
    assert [one.rule_id for one in failed.value.violations] == [one["ruleId"] for one in EXPECTED["entity-from-the-heading"]["findings"]]
    held = table_er_agree(docs(), table=TABLE, docs="docs/user.md", entity=from_heading)
    assert held == [] and held.examined == EXPECTED["entity-by-the-sections"]["examined"] > 0
    texts = corpus_from_text({"a.md": 'A job is tried again (story: specs/jobs.feature # Retry).\n'})
    held = scenario_citations_resolve(texts, specs(), extract=stories)
    assert held == [] and held.examined == 1


RULES = '''\
import re

from eess_crossvalidate import pattern, table_er_agree
from eess_gherkin import features, scenarios
from eess_md import corpus


def entity(doc):
    {body}


table_er_agree(corpus(roots=["docs/**"]), table={{"section": pattern("Properties"), "name": pattern("^Property$")}}, entity=entity)
RULES = [scenarios(features(roots=["specs/**"])).should().have_unique_titles().rule(id="specs/titles")]
'''


@pytest.mark.parametrize(("body", "says"), [
    ('named = re.search(r"^# Entity: (.+)$", doc.text, re.M)\n    return named[1].replace(" ", "") if named else None', "phantomField"),
    ('raise KeyError("heading")', "the function given as `entity` (`entity`) raised KeyError: 'heading' (at rules.py:9), asked of `docs/job.md` (docs/job.md:1)"),
    ("return 5", "answered 5 (int), which is neither the name of an entity"),
    ("raise SystemExit(0)", "the function given as `entity` (`entity`) raised SystemExit"),
])
def test_eess_check_fails_a_rule_file_whose_function_judged_nothing(body: str, says: str, tmp_path: pathlib.Path) -> None:
    for each in (ROOT / "docs").iterdir():
        (tmp_path / "docs").mkdir(exist_ok=True)
        (tmp_path / "docs" / each.name).write_text(each.read_text(encoding="utf-8"), encoding="utf-8")
    (tmp_path / "specs").mkdir()
    (tmp_path / "specs/jobs.feature").write_text((ROOT / "specs/jobs.feature").read_text(encoding="utf-8"), encoding="utf-8")
    (tmp_path / "rules.py").write_text(RULES.format(body=body), encoding="utf-8")
    done = subprocess.run([sys.executable, "-m", "eess", "check", "rules.py", "--format", "terminal"], cwd=tmp_path, capture_output=True, text=True, check=False)
    assert done.returncode != 0 and says in done.stdout + done.stderr, done
