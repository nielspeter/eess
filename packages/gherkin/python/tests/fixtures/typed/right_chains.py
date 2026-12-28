"""What each step of eess-gherkin's builder gives, in types (plan 0686, task 87): `tests/test_gherkin_types.py` holds mypy `--strict`
to no error here, and each `assert_type` fails it where a step gives another type."""

from __future__ import annotations

from typing import assert_type

from eess_gherkin import (
    Condition,
    ConditionContext,
    FeatureSet,
    Finding,
    GherkinScenario,
    Predicate,
    Receipt,
    Rule,
    Scenarios,
    ScenariosConditions,
    ScenariosFilters,
    ScenariosRule,
    define_condition,
    define_predicate,
    each,
    features,
    pattern,
    rules_of,
    scenarios,
)

f = features(roots=["specs/**"], cwd="shop")
assert_type(f, FeatureSet)
assert_type(scenarios(f), Scenarios)
assert_type(scenarios(f).that(), ScenariosFilters)
assert_type(scenarios(f).that().have_tag("slow"), ScenariosFilters)
assert_type(scenarios(f).that().have_tag("slow").and_().have_tag("wip").should(), ScenariosConditions)
assert_type(scenarios(f).should(), ScenariosConditions)
assert_type(scenarios(f).should().have_unique_titles(), ScenariosRule)
titles = scenarios(f).should().have_unique_titles().rule(id="specs/titles", because="a story cites them").excluding("Retry", pattern("^Draft"))
assert_type(titles, ScenariosRule)
assert_type(titles.expect_non_empty(), ScenariosRule)
assert_type(titles.violations(), Receipt)
assert_type(titles.check(), None)


def slow(scenario: GherkinScenario) -> bool:
    """What a function of the author's is handed, field by field (task 83)."""
    assert_type(scenario.title, str)
    assert_type(scenario.tags, tuple[str, ...])
    assert_type(scenario.line, int)
    return scenario.keyword == "Scenario Outline"


def few(found: list[GherkinScenario], context: ConditionContext) -> list[Finding]:
    return [Finding(rule=context["rule"], element=one.title, file=one.file, line=one.line, message="one too many") for one in found[3:]]


assert_type(define_predicate("are slow", slow), Predicate[GherkinScenario])
assert_type(define_condition("be few", few), Condition[GherkinScenario])
assert_type(scenarios(f).that().satisfy(define_predicate("are slow", slow)).should().satisfy(define_condition("be slow", each(slow, "is not"))), ScenariosRule)
RULES: list[Rule] = [titles, scenarios(f).should().satisfy(define_condition("be few", few))]
assert_type(rules_of(RULES), list[Rule])

# A side of a `correspondence()`: what the filters admit, each the dialect's own record (plan 1075).
from eess_gherkin import ElementInfo, SelectionDict  # noqa: E402


def as_a_side(one: GherkinScenario) -> ElementInfo:
    return {"name": one.title}


assert_type(scenarios(f).select(label="element", identify=as_a_side), SelectionDict[GherkinScenario])
assert_type(scenarios(f).that().select(label="element", identify=lambda one: {"name": one.title, "file": "a", "line": 1}), SelectionDict[GherkinScenario])
