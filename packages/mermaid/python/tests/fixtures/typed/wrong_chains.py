"""Chains that are wrong, each on a line of its own with the error mypy `--strict` must give it (plan 0686, task 87), whole: a chain
refused for another reason than its own proves nothing. `tests/test_mermaid_types.py` holds the errors of this file to these comments,
none more and none less."""

from __future__ import annotations

from typing import assert_type

from eess_mermaid import ClassesRule, DiagramClass, classes, define_condition, define_predicate, diagram, each

d = diagram("docs/architecture.mmd")


def drawn_with_methods(drawn: DiagramClass) -> bool:
    return bool(drawn.method_names)


classes(d).check()  # E: "Classes" has no attribute "check"  [attr-defined]
classes(d).should().and_()  # E: "ClassesConditions" has no attribute "and_"  [attr-defined]
classes(d).should().extend("Base").that()  # E: "ClassesRule" has no attribute "that"  [attr-defined]
classes("docs/architecture.mmd")  # E: Argument 1 to "classes" has incompatible type "str"; expected "Diagram"  [arg-type]
classes(d).should().extend()  # E: Too few arguments for "extend" of "ClassesConditions"  [call-arg]
classes(d).that().satisfy(define_condition("have methods", each(drawn_with_methods, "has none")))  # E: Argument 1 to "satisfy" of "ClassesFilters" has incompatible type "Condition[DiagramClass]"; expected "Predicate[DiagramClass]"  [arg-type]
classes(d).that().satisfy(define_predicate("have a node", lambda drawn: bool(drawn.node)))  # E: "DiagramClass" has no attribute "node"  [attr-defined]
assert_type(classes(d).that(), ClassesRule)  # E: Expression is of type "ClassesFilters", not "ClassesRule"  [assert-type]
classes(d).should().select(label="element", identify=lambda one: {"name": "x"})  # E: "ClassesConditions" has no attribute "select"  [attr-defined]
classes(d).select(label="element")  # E: Missing named argument "identify" for "select" of "ClassesFilters"  [call-arg]
