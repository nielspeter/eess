"""eess-gherkin in Python (plan 0686, task 82): a rule about feature files, written and judged from Python. Each verdict is asked
through `rule.check()` or `rule.violations()`, as an author asks it. How every dialect's rules are held, written into their plan and
ended is the runtime's, whose tests are eess's own; that each step makes the plan TypeScript's makes is the case replay's."""

from __future__ import annotations

import json
import pathlib
import pickle
import re
import textwrap
from typing import Any

import eess
import eess.internal
import eess_binding
import jsonschema
import pytest
from eess import _engine

import eess_gherkin
from eess_gherkin import (
    ArchConfigError,
    ArchRuleError,
    ArchWarning,
    CannotJudge,
    ConditionContext,
    EngineFault,
    FeatureSet,
    Finding,
    GherkinScenario,
    Refused,
    _runtime,
    define_condition,
    define_predicate,
    each,
    features,
    pattern,
    scenarios,
    silent,
)
from eess_gherkin._steps import SPELLING

REPO = pathlib.Path(__file__).resolve().parents[4]
API: dict[str, Any] = json.loads((REPO / "native/api/eess-gherkin.json").read_text(encoding="utf-8"))
SCHEMA: dict[str, Any] = json.loads((REPO / "native/conformance/eess-plan-1.schema.json").read_text(encoding="utf-8"))

#: Two scenarios of one title in one feature, and the title once more in another.
FEATURES = {
    "specs/jobs.feature": """\
        @jobs
        Feature: Jobs

          @slow @nightly
          Scenario: Retry
            Given a job

          Scenario Outline: Retry
            Given a job

          @slow
          Scenario: Cancel
            Given a job
        """,
    "specs/more/mail.feature": """\
        Feature: Mail

          Scenario: Retry
            Given a letter
        """,
}


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


def write(folder: pathlib.Path, files: dict[str, str]) -> None:
    for name, text in files.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(textwrap.dedent(text), encoding="utf-8")


@pytest.fixture
def folder(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    """A folder of feature files, run from."""
    write(tmp_path, FEATURES)
    monkeypatch.chdir(tmp_path)
    return tmp_path


# ---- a verdict ----------------------------------------------------------------------------------------------------------------------


def test_titles_that_are_not_unique_are_found_where_they_stand(folder: pathlib.Path) -> None:
    rule = scenarios(features(roots=["specs/**"])).should().have_unique_titles().rule(id="specs/titles", because="a story cites them")
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    jobs = str(folder / "specs/jobs.feature")
    assert [(one.file, one.line, one.rule_id, one.because) for one in failed.value.violations] == [
        (jobs, 5, "specs/titles", "a story cites them"), (jobs, 8, "specs/titles", "a story cites them")]
    assert "specs/jobs.feature › Retry has the same title as 1 other: specs/jobs.feature:8" in str(failed.value)
    found = rule.violations()
    assert found == failed.value.violations and found.examined == 4
    with pytest.warns(ArchWarning, match="Retry"):
        rule.warn()


def test_a_rule_that_holds_says_what_it_examined(folder: pathlib.Path) -> None:
    held = scenarios(features(roots=["specs/more/**"])).should().have_unique_titles()
    held.check()
    assert held.violations() == [] and held.violations().examined == 1


def test_a_filter_selects_what_is_judged(folder: pathlib.Path) -> None:
    every = scenarios(features(roots=["specs/**"]))
    for rule, examined, found in (
        (every.that().have_tag("slow").should().have_unique_titles(), 2, 0),
        (every.that().have_tag("slow").and_().have_tag("nightly").should().have_unique_titles(), 1, 0),
        (every.that().reside_in_feature_file("**/jobs.feature").should().have_unique_titles(), 3, 2),
        (every.that().reside_in_feature_file("**/mail.feature").should().have_unique_titles(), 1, 0),
    ):
        judged = rule.violations()
        assert (judged.examined, len(judged)) == (examined, found), rule.plan()


def test_a_rule_about_nothing_fails(folder: pathlib.Path) -> None:
    for tag in ("wip", "jobs"):  # `@jobs` is the feature's own
        rule = scenarios(features(roots=["specs/**"])).that().have_tag(tag).should().have_unique_titles()
        with pytest.raises(ArchRuleError, match="examined"):
            rule.check()
        rule.expect_empty().check()
    # A set with no feature file in it is a fault of the roots, which no declaration covers.
    none = scenarios(features(roots=["specs/*.md"])).should().have_unique_titles()
    for rule in (none, none.expect_empty()):
        with pytest.raises(ArchRuleError, match="loaded zero units"):
            rule.check()


def test_an_exclusion_leaves_the_others(folder: pathlib.Path) -> None:
    rule = scenarios(features(roots=["specs/**"])).should().have_unique_titles().rule(id="specs/titles")
    for one in ("specs/jobs.feature:5 › Retry", pattern(r"^SPECS/JOBS\.FEATURE:5", "i"), silent("specs/jobs.feature:5 › Retry", "only one of the sets has it")):
        (left,) = rule.excluding(one).violations()
        assert left.line == 8
    with pytest.raises(ArchRuleError, match="suppressed every one of them"):
        rule.excluding(pattern(".")).check()
    with pytest.raises(ArchRuleError, match=r"(?s)\[3 of 3\].*This exclusion excludes nothing: \"gone\" matches no finding of 'specs/titles'"):
        rule.excluding("gone").check()


# ---- the feature files --------------------------------------------------------------------------------------------------------------


def test_a_folder_that_is_not_there_is_refused_where_it_is_named(folder: pathlib.Path) -> None:
    with pytest.raises(ArchConfigError, match="could not be read: ENOENT.*gone") as refused:
        features(roots=["**"], cwd="gone")
    assert refused.value.subject == "features"
    write(folder, {"here/a.feature": "Feature: A\n\n  Scenario: B\n"})
    rule = scenarios(features(roots=["**"], cwd="here")).should().have_unique_titles()
    rule.check()
    (folder / "here/a.feature").unlink()
    (folder / "here").rmdir()
    with pytest.raises(Refused, match="the feature set does not load: ENOENT"):
        rule.check()


def test_an_answer_that_names_no_features_is_a_fault(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(_runtime, "asked", lambda *a: {"root": "/"})
    with pytest.raises(EngineFault, match="features"):
        features(roots=["**"])


def test_a_rule_is_judged_on_the_files_as_they_are_then(folder: pathlib.Path) -> None:
    rule = scenarios(features(roots=["specs/more/**"])).should().have_unique_titles()
    rule.check()
    write(folder, {"specs/more/mail.feature": "Feature: Mail\n\n  Scenario: Retry\n  Scenario: Retry\n"})
    with pytest.raises(ArchRuleError, match=r"\[2 of 2\]"):
        rule.check()


def test_the_folder_is_the_one_a_set_was_read_from(folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    rules = [scenarios(features(roots=["**"], **more)).should().have_unique_titles() for more in ({}, {"cwd": "specs"}, {"cwd": str(folder)}, {"cwd": ""})]
    (folder / "elsewhere").mkdir()
    monkeypatch.chdir(folder / "elsewhere")
    for rule in rules:
        assert (len(rule.violations()), rule.violations().examined) == (2, 4)
        # Any process judges it alike: what it stands on is its folder's name.
        assert pickle.loads(pickle.dumps(rule)).violations() == rule.violations()


#: What TypeScript names `specs/jobs.feature` by for each way to write `cwd`, where the process stands in the folder above: what
#: `features({ roots: ['**/jobs.feature'], cwd })` gives in Node.
@pytest.mark.parametrize(("cwd", "file"), [
    ("specs", "specs/jobs.feature"), ("./specs/", "specs/jobs.feature"), (".", "specs/jobs.feature"), ("", "specs/jobs.feature"),
    ("../{here}/specs", "../{here}/specs/jobs.feature"), (None, "{whole}/specs/jobs.feature"), ("{whole}/specs", "{whole}/specs/jobs.feature"),
])
def test_a_file_is_named_as_typescript_names_it(cwd: str | None, file: str, folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    placed = {"here": folder.name, "whole": str(folder)}
    named = {} if cwd is None else {"cwd": cwd.format(**placed)}
    rule = scenarios(features(roots=["**/jobs.feature"], **named)).should().have_unique_titles()
    file = file.format(**placed)
    assert {one.file for one in rule.violations()} == {file}
    with pytest.raises(ArchRuleError, match=r"\n  specs/jobs\.feature:5 — "):
        rule.check()
    # What excludes it is written once for both languages, at every end of the rule.
    for end in (rule.excluding(file).check, rule.excluding(file).warn, rule.excluding(pattern(f"^{re.escape(file)}$")).check):
        with pytest.raises(ArchRuleError, match="suppressed every one of them"):
            end()
    # From another folder that name is another file's, or none's: it is written from there, and an exclusion by the old one is told so.
    write(folder, {"elsewhere/specs/jobs.feature": "Feature: Jobs\n\n  Scenario: Retry\n    Given a job\n"})
    monkeypatch.chdir(folder / "elsewhere")
    assert {one.file for one in rule.violations()} == {file if file.startswith("/") else "../specs/jobs.feature"}
    with pytest.raises(ArchRuleError, match=r"\n  \.\./specs/jobs\.feature:5 — "):
        rule.check()
    if not file.startswith("/"):
        *left, unused = rule.excluding(file).violations()
        assert len(left) == 2 and unused.message.startswith(f'This exclusion excludes nothing: "{file}"')


def test_a_rule_is_judged_in_the_folder_it_was_asked_in(folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """Another thread may move the process while a rule is judged: a clean file of the same name there is not the one judged."""
    write(folder, {"elsewhere/specs/jobs.feature": "Feature: Jobs\n\n  Scenario: Retry\n    Given a job\n"})
    rule = scenarios(features(roots=["**/jobs.feature"], cwd="specs")).should().have_unique_titles()

    def moved(*args: Any) -> dict[str, Any]:
        monkeypatch.chdir(folder / "elsewhere")
        return _engine.judged(*args)

    monkeypatch.setattr("eess._runtime.judged", moved)
    with pytest.raises(ArchRuleError, match=r"\n  specs/jobs\.feature:5 — "):
        rule.check()


def test_a_set_is_what_a_rule_is_about() -> None:
    wrong: Any
    for wrong in ("specs", ["**"], None):
        with pytest.raises((TypeError, ValueError)):
            scenarios(wrong)
    options: Any
    for options in ({}, {"roots": "**"}, {"roots": [1]}, {"roots": ["**"], "cwd": None}, {"roots": ["**"], "root": "specs"}):
        with pytest.raises((TypeError, ValueError)):
            features(**options)


# ---- what is not judged ------------------------------------------------------------------------------------------------------------


def titles(rule: Any) -> list[tuple[str, str, int, str]]:
    return [(each.element, pathlib.Path(each.file).name, each.line, each.message) for each in rule.violations()]


def test_a_function_of_the_authors_reads_a_scenarios_fields_and_a_rule_fails_by_them(folder: pathlib.Path) -> None:
    # Plan 0686, tasks 83 and 85: a scenario is a typed record, and the engine's calls are answered.
    every = scenarios(features(roots=["specs/**"]))
    handed: list[GherkinScenario] = []

    def slow(scenario: GherkinScenario) -> bool:
        handed.append(scenario)
        return "slow" in scenario.tags

    def named_after_its_file(scenario: GherkinScenario) -> bool:
        return scenario.rel_path == "specs/jobs.feature" and scenario.title.lower() in scenario.file and scenario.keyword == "Scenario"

    rule = every.that().satisfy(define_predicate("are slow", slow)).should().satisfy(define_condition("be named after its file", each(named_after_its_file, "is not")))
    assert titles(rule) == [("Retry", "jobs.feature", 5, "is not"), ("Cancel", "jobs.feature", 12, "is not")]
    assert [(one.title, one.keyword, one.feature, one.line, one.tags) for one in handed] == [
        ("Retry", "Scenario", "Jobs", 5, ("slow", "nightly")), ("Retry", "Scenario Outline", "Jobs", 8, ()),
        ("Cancel", "Scenario", "Jobs", 12, ("slow",)), ("Retry", "Scenario", "Mail", 3, ())]
    with pytest.raises(ArchRuleError, match="is not"):
        rule.check()

    def one_of_a_title(found: list[GherkinScenario], context: ConditionContext) -> list[Finding]:
        return [Finding(rule=context["rule"], element=one.title, file=one.file, line=one.line, message=f"one of {len(found)}") for one in found if one.feature == "Mail"]

    assert titles(every.should().satisfy(define_condition("be alone", one_of_a_title))) == [("Retry", "mail.feature", 3, "one of 4")]


def test_an_unread_is_no_answer_here_and_refuses_the_rule(folder: pathlib.Path) -> None:
    # The second review of pull request 453, B2: this dialect has no element that is read in part, and `Unread` raised by a function
    # was answered as "nothing known", which its engine reads as "not selected": one element left the rule, and nothing said so.
    def some(element: Any) -> bool:
        if element.title == "Cancel":
            raise eess.internal.Unread("x")
        return True

    every = scenarios(features(roots=["specs/**"]))
    fails: eess.Condition[Any] = define_condition("fail", each(lambda element: False, "fails"))
    for rule in (every.that().satisfy(define_predicate("p", some)).should().satisfy(fails), every.should().satisfy(define_condition("c", each(some, "fails")))):
        for judge in (rule.check, rule.warn, rule.violations):
            with pytest.raises(ArchConfigError, match="raised Unread.*asked of `" + "Cancel" + "`.*so the rule judged nothing") as refused:
                judge()
            assert refused.value.reason == "author-function-raised"


def test_every_field_the_description_says_of_a_scenario_is_sent_and_no_other(folder: pathlib.Path) -> None:
    # `check:api` names this test as what holds eess-gherkin's description of its element to its engine (`HELD_BY`, scripts/check-api.mjs).
    [record] = API["elements"]
    said = asked_of_the_engine("features", roots=["specs/**"])
    sent = [scenario for feature in said["features"] for scenario in feature["scenarios"]]
    assert len(sent) == 4 and all(set(scenario) == {field["name"] for field in record["fields"]} for scenario in sent)
    assert not [field for field in record["fields"] if "host" in field or field.get("optional")]


def asked_of_the_engine(op: str, **members: object) -> dict[str, Any]:
    return eess.internal.asked(_runtime.HOOK.engine.judge, _runtime._request(op, str(pathlib.Path.cwd()), **members), op)


def cannot(scenario: GherkinScenario) -> bool:
    raise CannotJudge("its steps are not read")


async def later(scenario: GherkinScenario) -> bool:
    return True


@pytest.mark.parametrize(("test", "reason", "says"), [
    (lambda scenario: scenario.steps, "author-function-raised", "raised AttributeError"),
    (lambda scenario: None, "author-function-answered-no-bool", "answered None"),
    (lambda scenario: "yes", "author-function-answered-no-bool", "answered 'yes'"),
    (later, "author-function-answered-no-bool", "a coroutine"),
    (lambda scenario: exit(0), "author-function-raised", "raised SystemExit"),
    # The kernel's rule over scenarios has no finding for what is not judged: said by name, never left out of the rule.
    (cannot, "cannot-judge-not-taken", 'raised CannotJudge\\("its steps are not read"\\)'),
])
def test_a_function_that_answers_no_bool_refuses_the_rule_and_never_passes(folder: pathlib.Path, test: Any, reason: str, says: str) -> None:
    every = scenarios(features(roots=["specs/**"]))
    for rule in (every.that().satisfy(define_predicate("mine", test)).should().have_unique_titles(),
                 every.should().satisfy(define_condition("fine", each(test, "is not")))):
        for judge in (rule.check, rule.warn, rule.violations):
            with pytest.raises(ArchConfigError, match=f"{says}.*asked of `Retry` \\(specs/jobs.feature:5\\).*so the rule judged nothing") as refused:
                judge()
            assert refused.value.reason == reason
    for wrong in (lambda found, context: "none", lambda found, context: [found[0]], lambda found, context: found[9]):
        with pytest.raises(ArchConfigError, match="so the rule judged nothing"):
            every.should().satisfy(define_condition("fine", wrong)).check()  # type: ignore[arg-type]


def test_a_scenario_the_engine_names_and_the_files_do_not_hold_is_a_fault(folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    # The engine names a scenario by its place among those it read; a file that went between its reading and this one is no other scenario.
    rule = scenarios(features(roots=["specs/**"])).that().satisfy(define_predicate("mine", lambda scenario: True)).should().have_unique_titles()
    monkeypatch.setattr(_runtime, "_scenarios", lambda plan, here: [])
    with pytest.raises(EngineFault, match="element-not-read.*the engine named the scenario 0, and the feature files hold 0"):
        rule.check()


# ---- its words ----------------------------------------------------------------------------------------------------------------------


def test_what_it_says_is_in_pythons_words(folder: pathlib.Path) -> None:
    every = scenarios(features(roots=["specs/**"]))
    titles = every.should().have_unique_titles()
    said = []
    for rule in (titles, titles.excluding("gone"), titles.excluding(pattern(".")), titles.expect_empty(), titles.expect_all_excluded(),
                 every.that().have_tag("wip").should().have_unique_titles(), every.that().have_tag("wip").should().have_unique_titles().expect_non_empty()):
        with pytest.raises(ArchRuleError) as failed:
            rule.check()
        said.append(str(failed.value))
    text = "\n".join(said)
    assert ".expect_empty()" in text and ".excluding(" in text, text
    assert [name for name in SPELLING if re.search(rf"\b{name}\b", text)] == [], text


def test_a_plan_is_as_every_host_writes_it(folder: pathlib.Path) -> None:
    schema = jsonschema.Draft202012Validator({"$ref": "#/$defs/plan-with-no-null", "$defs": SCHEMA["$defs"]})
    here = features(roots=["**/*.feature"], cwd=str(REPO / "packages/gherkin/tests/fixtures"))
    rule = scenarios(here).that().have_tag("slow").should().have_unique_titles().rule(id="a").excluding("x", silent("y", "why"))
    schema.validate(rule.plan())
    [head, *steps] = rule.plan()["chain"]
    assert head["from"] == "@nielspeter/eess-gherkin" and all("from" not in step for step in steps)
    # A rule that is read says the call as it was written; one that is judged says the folder that was read.
    assert "cwd" not in scenarios(features(roots=["*.feature"])).should().have_unique_titles().plan()["chain"][0]["args"][0]["chain"][0]["args"][0]
    assert isinstance(here, FeatureSet)


# ---- the package -------------------------------------------------------------------------------------------------------------------


def test_the_example_the_package_opens_with_is_a_rule(folder: pathlib.Path) -> None:
    example = textwrap.dedent("\n".join(line for line in (eess_gherkin.__doc__ or "").splitlines() if line.startswith("    ")))
    with pytest.raises(ArchRuleError, match="Retry"):
        exec(example, {})
    (folder / "specs/jobs.feature").unlink()
    exec(example, {})


def test_one_dialect_is_enough_to_install() -> None:
    # Plan 0089: what a rule file needs of the kernel, its dialect hands on.
    assert {*eess.__all__} <= {*eess_gherkin.__all__} and len({*eess_gherkin.__all__}) == len(eess_gherkin.__all__)
    assert all(getattr(eess_gherkin, name) is getattr(eess, name) for name in eess.__all__)


def test_every_call_a_rule_is_written_with_is_offered() -> None:
    offered = {f["name"] for f in API["functions"] if f["role"] in ("entry", "value")}
    assert offered == {"features", "scenarios"} and all(hasattr(eess_gherkin, name) for name in offered)
