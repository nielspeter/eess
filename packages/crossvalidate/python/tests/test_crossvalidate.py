"""eess-crossvalidate in Python (plan 0686, task 82): two dialects held to each other, asked from Python. A function judges as it is
called, and what it finds is raised, as an author sees it. How a preset is ended is the runtime's, whose tests are eess's own."""

from __future__ import annotations

import dataclasses
import json
import pathlib
import re
import subprocess
import sys
import textwrap
from typing import Any

import eess
import eess.internal
import eess_binding
import eess_gherkin
import eess_md
import jsonschema
import pytest

import eess_crossvalidate
from eess_crossvalidate import (
    ArchConfigError,
    ArchRuleError,
    ArchWarning,
    ExtractedCitation,
    Refused,
    _runtime,
    pattern,
    scenario_citations_resolve,
    table_er_agree,
)
from eess_crossvalidate._steps import SPELLING
from eess_gherkin import features
from eess_md import corpus, corpus_from_text

REPO = pathlib.Path(__file__).resolve().parents[4]
API: dict[str, Any] = json.loads((REPO / "native/api/eess-crossvalidate.json").read_text(encoding="utf-8"))
SCHEMA: dict[str, Any] = json.loads((REPO / "native/conformance/eess-plan-1.schema.json").read_text(encoding="utf-8"))

#: A story that cites three scenarios, one of them gone, and one file by a name two files end in.
FILES = {
    "docs/story.md": """\
        # Jobs

        A job is tried again (`specs/jobs.feature` "Retry"), or given up (`jobs.feature` "Cancel").

        A letter is sent once (`specs/mail/jobs.feature` "Once").

        ```
        `specs/never.feature` in a code block cites nothing
        ```
        """,
    "docs/more/other.md": "# Other\n\nSee `specs/gone.feature`.\n",
    "specs/jobs.feature": "Feature: Jobs\n\n  Scenario: Retry\n    Given a job\n",
    "specs/mail/jobs.feature": "Feature: Mail\n\n  Scenario: Twice\n    Given a letter\n",
}


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture
def folder(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    for name, text in FILES.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(textwrap.dedent(text), encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    return tmp_path


def docs() -> eess_md.Corpus:
    return corpus(roots=["docs/**"])


def specs() -> eess_gherkin.FeatureSet:
    return features(roots=["specs/**/*.feature"])


# ---- a verdict ----------------------------------------------------------------------------------------------------------------------


def test_a_citation_of_no_scenario_is_found_on_its_line(folder: pathlib.Path) -> None:
    with pytest.raises(ArchRuleError) as failed:
        scenario_citations_resolve(docs(), specs())
    found = failed.value.violations
    assert [(one.element, one.line, one.message) for one in found] == [
        ("docs/more/other.md:3", 3, "cites `specs/gone.feature` — no such feature file in the set"),
        ("docs/story.md:3", 3, "cites `jobs.feature` — ambiguous, matches 2 feature files (specs/jobs.feature, specs/mail/jobs.feature)"),
        ("docs/story.md:5", 5, "cites 'Once' in `specs/mail/jobs.feature` — no such scenario in that feature file"),
    ]
    assert {one.rule_id for one in found} == {"crossval/scenario-citations-resolve"}
    # Four are cited, and the one in a code block is none of them.
    assert scenario_citations_resolve(docs(), specs(), report="return").examined == 4


def test_it_is_ended_as_its_author_says(folder: pathlib.Path) -> None:
    returned = scenario_citations_resolve(docs(), specs(), report="return")
    assert len(returned) == 3
    with pytest.warns(ArchWarning, match="gone.feature"):
        assert scenario_citations_resolve(docs(), specs(), report="warn") == returned
    # One folder of them cites what is there.
    (folder / "docs/more/other.md").write_text('`specs/jobs.feature` "Retry"\n', encoding="utf-8")
    held = scenario_citations_resolve(docs(), specs(), dir="docs/more/**")
    assert held == [] and held.examined == 1


def test_a_corpus_that_cites_nothing_fails(folder: pathlib.Path) -> None:
    (folder / "docs/more/other.md").write_text("# Other\n", encoding="utf-8")
    with pytest.raises(ArchRuleError, match="examined"):
        scenario_citations_resolve(docs(), specs(), dir="docs/more/**")
    assert scenario_citations_resolve(docs(), specs(), dir="docs/more/**", expect_empty=True).examined == 0
    with pytest.raises(ArchRuleError, match="the declaration has expired"):
        scenario_citations_resolve(docs(), specs(), expect_empty=True)


# What eess answered TypeScript's own tests, recorded: the calls of the one function that takes no function of the author's.
RECORDED = json.loads((REPO / "native/conformance/cases/functions/eess-crossvalidate/scenarioCitationsResolve.json").read_text(encoding="utf-8"))


def in_python(recorded: str) -> str:
    """What the kernel says otherwise to an author who writes Python: an option by its name here, and no tsconfig."""
    for typescript, python in (("expectEmpty", "expect_empty"), ("an unreadable config", "roots that hold no file"), ("the tsconfig", "its roots")):
        recorded = recorded.replace(typescript, python)
    return recorded


@pytest.mark.parametrize("case", RECORDED["cases"], ids=lambda case: case["key"])
def test_each_recorded_call_finds_what_it_found_from_typescript(case: dict[str, Any], tmp_path: pathlib.Path) -> None:
    def there(value: Any) -> Any:
        """A recorded value where this test runs: the repository's own files, and a folder of the test's own."""
        if isinstance(value, str):
            return re.sub(r"/tmp/citations-fences-\w+", str(tmp_path), value.replace("<EESS>", str(REPO)))
        if isinstance(value, dict):
            return {there(key): there(each) for key, each in value.items() if each != {"$undefined": True}}
        return [there(each) for each in value] if isinstance(value, list) else value

    def made(value: Any) -> Any:
        [given] = there(value["$made"]["input"])
        for tree in there(value["$made"].get("trees", [])):
            for path, text in tree["files"].items():
                pathlib.Path(path).parent.mkdir(parents=True, exist_ok=True)
                pathlib.Path(path).write_text(text, encoding="utf-8")
        make: Any = {"corpus": corpus, "corpusFromText": corpus_from_text, "features": features}[value["$made"]["function"]]
        return make(given) if make is corpus_from_text else make(**given)

    read, feature_files, *options = case["input"]
    asked = {{"expectEmpty": "expect_empty"}.get(key, key): each for given in options for key, each in there(given).items()}
    receipt = case["output"] if "output" in case else case["threw"]["props"]["violations"]
    ask: Any = scenario_citations_resolve
    if "threw" in case:
        with pytest.raises(ArchRuleError):
            ask(made(read), made(feature_files), **asked)
        asked["report"] = "return"
    found = ask(made(read), made(feature_files), **asked)
    assert found.examined == receipt["props"]["examined"]
    said = [there(one) for one in receipt["$array"]]
    assert [(one.element, one.file, one.line, one.rule_id) for one in found] == [
        (one["element"], one["file"], one["line"], one["ruleId"]) for one in said]
    for one, recorded in zip(found, said, strict=True):
        assert (one.message, one.because) == (in_python(recorded["message"]), recorded.get("because"))


# ---- what it reads ------------------------------------------------------------------------------------------------------------------


def test_the_files_are_read_as_it_is_called(folder: pathlib.Path) -> None:
    read, feature_files = docs(), specs()
    assert len(scenario_citations_resolve(read, feature_files, report="return")) == 3
    (folder / "specs/gone.feature").write_text("Feature: Back\n", encoding="utf-8")
    (folder / "docs/story.md").write_text("# Jobs\n", encoding="utf-8")
    assert scenario_citations_resolve(read, feature_files) == []


def test_the_folder_is_the_one_each_was_read_from(folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    before = scenario_citations_resolve(docs(), specs(), report="return")
    for read, feature_files in ((docs(), specs()),
                                (corpus(roots=["**"], cwd="docs"), features(roots=["specs/**"], cwd=".")),
                                (corpus(roots=["docs/**"], cwd=str(folder)), features(roots=["specs/**"], cwd=str(folder)))):
        here = scenario_citations_resolve(read, feature_files, report="return")
        (folder / "elsewhere/docs").mkdir(parents=True, exist_ok=True)
        monkeypatch.chdir(folder / "elsewhere")
        there = scenario_citations_resolve(read, feature_files, report="return")
        # Each file as it is named from there, for the name it had is another file's by then. A whole one is the same.
        assert there == [dataclasses.replace(one, file=one.file if one.file.startswith("/") else f"../{one.file}") for one in here]
        assert (len(here), here.examined) == (len(before), before.examined)
        monkeypatch.chdir(folder)


#: What TypeScript names `docs/story.md` by for each way to write the `cwd` of its corpus, where that of the features is another.
@pytest.mark.parametrize("specs_in", [{}, {"cwd": "."}, {"cwd": "docs/.."}])
@pytest.mark.parametrize(("cwd", "file"), [
    ("docs", "docs/story.md"), ("./docs", "docs/story.md"), (".", "docs/story.md"), (None, "{whole}/docs/story.md"), ("{whole}/docs", "{whole}/docs/story.md")])
def test_a_file_is_named_as_typescript_names_it(cwd: str | None, file: str, specs_in: Any, folder: pathlib.Path) -> None:
    named: Any = {} if cwd is None else {"cwd": cwd.format(whole=folder)}
    found = scenario_citations_resolve(corpus(roots=["**/story.md"], **named), features(roots=["specs/**"], **specs_in), report="return")
    assert found and {one.file for one in found} == {file.format(whole=folder)}


def test_two_values_of_two_folders_are_each_read_from_their_own(folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    (folder / "elsewhere").mkdir()
    before = scenario_citations_resolve(corpus(roots=["**"], cwd="docs"), features(roots=["**"], cwd="specs"), report="return")
    cited = corpus(roots=["**"], cwd="docs")
    monkeypatch.chdir(folder / "elsewhere")
    after = scenario_citations_resolve(cited, features(roots=["**"], cwd="../specs"), report="return")
    assert before and [(one.file, one.line) for one in after] == [(f"../{one.file}", one.line) for one in before]


def test_texts_are_a_corpus_too(folder: pathlib.Path) -> None:
    texts = corpus_from_text({"docs/a.md": '`specs/jobs.feature` "Retry" and\n`specs/jobs.feature` "Never"\n'})
    (one,) = scenario_citations_resolve(texts, specs(), report="return")
    assert (one.line, one.message) == (2, "cites 'Never' in `specs/jobs.feature` — no such scenario in that feature file")


# ---- what is refused ----------------------------------------------------------------------------------------------------------------


def test_what_is_no_corpus_and_no_feature_files_is_refused(folder: pathlib.Path) -> None:
    ask: Any = scenario_citations_resolve
    for given in ((), (docs(),), (specs(), docs()), ("docs/**", specs()), (docs(), None)):
        with pytest.raises((TypeError, ValueError)):
            ask(*given)
    for options in ({"dir": None}, {"dir": 1}, {"report": "throw"}, {"expectEmpty": True}, {"extract": "x"}):
        with pytest.raises((TypeError, ValueError)):
            ask(docs(), specs(), **options)


def test_a_function_of_the_authors_is_asked_and_never_passed_over(folder: pathlib.Path) -> None:
    # Refused by name until the runtime called it (plan 0686, task 120): what it does now, and what it does that is no answer, is
    # `test_crossvalidate_functions.py`'s.
    def cited(line: str) -> list[ExtractedCitation]:
        return [{"path": "specs/gone.feature"}] if "tried again" in line else []

    (found,) = scenario_citations_resolve(docs(), specs(), extract=cited, report="return")
    assert (found.line, found.message) == (3, "cites `specs/gone.feature` — no such feature file in the set")
    # No document here draws an entity, which is a finding and no pass.
    with pytest.raises(ArchRuleError, match="examined"):
        table_er_agree(docs(), table={"section": pattern("Properties"), "name": pattern("Name")}, entity=lambda doc: "Job")


OF_A_PROJECT = sorted(
    {f["name"] for f in API["functions"] if any(p["type"].get("value", {}).get("dialect") == "eess-ts" for p in f["params"])})


@pytest.mark.parametrize("name", OF_A_PROJECT)
def test_one_that_binds_a_typescript_project_refuses_by_name(name: str) -> None:
    assert len(OF_A_PROJECT) == 8
    ask: Any = getattr(eess_crossvalidate, SPELLING[name])
    for given in ((), (docs(),), (docs(), object())):
        with pytest.raises(Refused, match="keep it in a rule file in TypeScript") as refused:
            ask(*given, report="return")
        assert (refused.value.subject, refused.value.reason) == (SPELLING[name], "rule-kind-not-ported")


def test_a_corpus_that_is_no_more_is_refused_in_pythons_words(folder: pathlib.Path) -> None:
    read = corpus(roots=["docs/*.md", "docs/more/**"])
    (folder / "docs/more/other.md").unlink()
    with pytest.raises((ArchConfigError, Refused), match=r"'docs/more/\*\*' matches no file") as refused:
        scenario_citations_resolve(read, specs())
    assert "expect_empty_roots" in str(refused.value) and "expectEmptyRoots" not in str(refused.value)


def test_what_it_says_is_in_pythons_words(folder: pathlib.Path) -> None:
    said = []
    for options in ({}, {"expect_empty": True}, {"dir": "none/**"}, {"dir": "none/**", "report": "warn"}):
        ask: Any = scenario_citations_resolve
        with pytest.raises(ArchRuleError) as failed:
            ask(docs(), specs(), **options)
        said.append(str(failed.value))
    text = "\n".join(said)
    assert "expect_empty" in text, text
    assert [name for name in SPELLING if re.search(rf"\b{name}\b", text)] == [], text


def test_a_request_is_as_the_schema_says(folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    asked: list[dict[str, Any]] = []
    whole = _runtime.HOOK.request

    def request(plan: dict[str, Any], writing: eess.internal.Writing) -> dict[str, Any]:
        asked.append(whole(plan, writing))
        return asked[-1]

    monkeypatch.setattr(_runtime.HOOK, "request", request)
    scenario_citations_resolve(docs(), specs(), dir="docs/**", report="return")
    jsonschema.Draft202012Validator({"$ref": "#/$defs/eess-crossvalidate-call", "$defs": SCHEMA["$defs"]}).validate(asked[0])
    assert (asked[0]["function"], asked[0]["args"][2]) == ("scenarioCitationsResolve", {"dir": "docs/**", "report": "return"})


# ---- the package -------------------------------------------------------------------------------------------------------------------


def test_the_example_the_package_opens_with_judges(folder: pathlib.Path) -> None:
    example = textwrap.dedent("\n".join(line for line in (eess_crossvalidate.__doc__ or "").splitlines() if line.startswith("    ")))
    with pytest.raises(ArchRuleError, match="gone.feature"):
        exec(example, {})


def test_eess_check_counts_what_it_found(folder: pathlib.Path) -> None:
    (folder / "rules.py").write_text(
        "from eess_crossvalidate import scenario_citations_resolve\nfrom eess_gherkin import features, scenarios\n"
        "from eess_md import corpus\n\nspecs = features(roots=[\"specs/**\"])\n"
        "scenario_citations_resolve(corpus(roots=[\"docs/**\"]), specs)\n"
        "RULES = [scenarios(specs).should().have_unique_titles().rule(id=\"specs/titles\")]\n", encoding="utf-8")
    done = subprocess.run([sys.executable, "-m", "eess", "check", "rules.py"], cwd=folder, capture_output=True, text=True, check=False)
    assert done.returncode == 1 and "specs/gone.feature" in done.stdout + done.stderr, done


def test_each_thing_of_eess_is_handed_on_and_every_call_is_offered_or_left_out() -> None:
    assert {*eess.__all__} <= {*eess_crossvalidate.__all__} and len({*eess_crossvalidate.__all__}) == len(eess_crossvalidate.__all__)
    assert all(getattr(eess_crossvalidate, name) is getattr(eess, name) for name in eess.__all__)
    # A corpus is eess-md's own, and its feature files are eess-gherkin's.
    assert (eess_crossvalidate.Corpus, eess_crossvalidate.FeatureSet, eess_crossvalidate.MdDocument) == (eess_md.Corpus, eess_gherkin.FeatureSet, eess_md.MdDocument)
    judged = {SPELLING.get(f["name"], f["name"]) for f in API["functions"] if f["role"] == "judge"}
    offered = {name for name in judged if hasattr(eess_crossvalidate, name)}
    # `files()` judges nothing: it is a side of the kernel's `correspondence()`, written by hand (`eess_crossvalidate._files`).
    assert offered == {"scenario_citations_resolve", "table_er_agree", "files", *(SPELLING[name] for name in OF_A_PROJECT)}
