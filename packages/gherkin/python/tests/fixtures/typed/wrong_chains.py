"""Chains that are wrong, each on a line of its own with the error mypy `--strict` must give it (plan 0686, task 87), whole: a chain
refused for another reason than its own proves nothing. `tests/test_gherkin_types.py` holds the errors of this file to these comments,
none more and none less."""

from __future__ import annotations

from typing import assert_type

from eess_gherkin import GherkinScenario, ScenariosRule, define_condition, define_predicate, each, features, scenarios

f = features(roots=["specs/**"])


def tagged(scenario: GherkinScenario) -> bool:
    return bool(scenario.tags)


scenarios(f).check()  # E: "Scenarios" has no attribute "check"  [attr-defined]
scenarios(f).should().have_tag("slow")  # E: "ScenariosConditions" has no attribute "have_tag"  [attr-defined]
scenarios(f).that().have_unique_titles()  # E: "ScenariosFilters" has no attribute "have_unique_titles"  [attr-defined]
scenarios(f).should().have_unique_titles().that()  # E: "ScenariosRule" has no attribute "that"  [attr-defined]
scenarios("specs/**")  # E: Argument 1 to "scenarios" has incompatible type "str"; expected "FeatureSet"  [arg-type]
features(roots="specs/**")  # E: Argument "roots" to "features" has incompatible type "str"; expected "list[str] | tuple[str, ...]"  [arg-type]
scenarios(f).that().have_tag()  # E: Too few arguments for "have_tag" of "ScenariosFilters"  [call-arg]
scenarios(f).that().satisfy(define_condition("be tagged", each(tagged, "is not")))  # E: Argument 1 to "satisfy" of "ScenariosFilters" has incompatible type "Condition[GherkinScenario]"; expected "Predicate[GherkinScenario]"  [arg-type]
scenarios(f).that().satisfy(define_predicate("have steps", lambda scenario: bool(scenario.steps)))  # E: "GherkinScenario" has no attribute "steps"  [attr-defined]
assert_type(scenarios(f).that(), ScenariosRule)  # E: Expression is of type "ScenariosFilters", not "ScenariosRule"  [assert-type]
scenarios(f).should().select(label="element", identify=lambda one: {"name": "x"})  # E: "ScenariosConditions" has no attribute "select"  [attr-defined]
scenarios(f).select(label="element")  # E: Missing named argument "identify" for "select" of "ScenariosFilters"  [call-arg]
