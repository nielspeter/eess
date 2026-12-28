"""What each step of eess-mermaid's builder gives, in types (plan 0686, task 87): `tests/test_mermaid_types.py` holds mypy `--strict`
to no error here, and each `assert_type` fails it where a step gives another type."""

from __future__ import annotations

from typing import assert_type

from eess_mermaid import (
    Classes,
    ClassesConditions,
    ClassesFilters,
    ClassesRule,
    Condition,
    ConditionContext,
    Diagram,
    DiagramClass,
    Finding,
    Predicate,
    Receipt,
    Rule,
    classes,
    define_condition,
    define_predicate,
    diagram,
    each,
    pattern,
    rules_of,
)

d = diagram("docs/architecture.mmd")
assert_type(d, Diagram)
assert_type(classes(d), Classes)
assert_type(classes(d).that(), ClassesFilters)
assert_type(classes(d).that().have_stereotype("repository"), ClassesFilters)
assert_type(classes(d).that().have_stereotype("repository").should(), ClassesConditions)
assert_type(classes(d).should().extend("BaseRepository"), ClassesRule)
stored = classes(d).that().have_stereotype("repository").should().extend("BaseRepository").rule(id="shop/stored").excluding(pattern("^Legacy"))
assert_type(stored, ClassesRule)
assert_type(stored.expect_non_empty(), ClassesRule)
assert_type(stored.violations(), Receipt)
assert_type(stored.check(), None)


def service(drawn: DiagramClass) -> bool:
    """What a function of the author's is handed, field by field (task 83)."""
    assert_type(drawn.name, str)
    assert_type(drawn.stereotypes, tuple[str, ...])
    assert_type(drawn.method_names, tuple[str, ...])
    return "service" in drawn.stereotypes


def few(found: list[DiagramClass], context: ConditionContext) -> list[Finding]:
    return [Finding(rule=context["rule"], element=one.name, file="docs/architecture.mmd", line=1, message="one too many") for one in found[9:]]


assert_type(define_predicate("are services", service), Predicate[DiagramClass])
assert_type(define_condition("be few", few), Condition[DiagramClass])
assert_type(classes(d).that().satisfy(define_predicate("are services", service)).should().satisfy(define_condition("be services", each(service, "is none"))), ClassesRule)
RULES: list[Rule] = [stored, classes(d).should().satisfy(define_condition("be few", few))]
assert_type(rules_of(RULES), list[Rule])

# A side of a `correspondence()`: what the filters admit, each the dialect's own record (plan 1075).
from eess_mermaid import ElementInfo, SelectionDict  # noqa: E402


def as_a_side(one: DiagramClass) -> ElementInfo:
    return {"name": one.name}


assert_type(classes(d).select(label="element", identify=as_a_side), SelectionDict[DiagramClass])
assert_type(classes(d).that().select(label="element", identify=lambda one: {"name": one.name, "file": "a", "line": 1}), SelectionDict[DiagramClass])
