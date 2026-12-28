"""eess-mermaid: rules about Mermaid's class diagrams, written in Python and judged by eess's native engine (ADR-027). A rule reads
as it is meant, and is judged by its terminal:

    from eess_mermaid import classes, diagram

    kernel = diagram("docs/architecture.mmd")
    classes(kernel).that().have_stereotype("repository").should().extend("BaseRepository").check()

The builder is generated from eess-mermaid's description (`native/api/eess-mermaid.json`), which is TypeScript's: a rule means the
same in both languages. An option you do not want is left out: `None` is refused where it is written, for a rule whose option was
lost would judge something else than you wrote. What eess raises is typed, and re-exported here."""

from eess.internal import fits

fits("eess-mermaid")  # before anything of `eess` this version needs is asked for

from eess import ArchConfigError as ArchConfigError
from eess import ArchRuleError as ArchRuleError
from eess import ArchWarning as ArchWarning
from eess import CannotJudge as CannotJudge
from eess import Condition as Condition
from eess import ConditionContext as ConditionContext
from eess import Correspondence as Correspondence
from eess import CorrespondenceConditions as CorrespondenceConditions
from eess import CorrespondenceKeyBy as CorrespondenceKeyBy
from eess import CorrespondenceRule as CorrespondenceRule
from eess import CorrespondenceSuggest as CorrespondenceSuggest
from eess import ElementInfo as ElementInfo
from eess import EngineFault as EngineFault
from eess import Finding as Finding
from eess import Pattern as Pattern
from eess import Predicate as Predicate
from eess import Receipt as Receipt
from eess import Refused as Refused
from eess import Rule as Rule
from eess import SelectionDict as SelectionDict
from eess import SilentExclusion as SilentExclusion
from eess import and_ as and_
from eess import correspondence as correspondence
from eess import define_condition as define_condition
from eess import define_predicate as define_predicate
from eess import each as each
from eess import not_ as not_
from eess import or_ as or_
from eess import pattern as pattern
from eess import rules_of as rules_of
from eess import rules_test as rules_test
from eess import silent as silent

from eess_mermaid._builder import *  # noqa: F403
from eess_mermaid._runtime import Diagram as Diagram
from eess_mermaid._runtime import mermaid_parser as mermaid_parser

__all__ = [
    "ArchConfigError",
    "ArchRuleError",
    "ArchWarning",
    "CannotJudge",
    "Classes",
    "ClassesConditions",
    "ClassesFilters",
    "ClassesRule",
    "Condition",
    "ConditionContext",
    "Correspondence",
    "CorrespondenceConditions",
    "CorrespondenceKeyBy",
    "CorrespondenceRule",
    "CorrespondenceSuggest",
    "Diagram",
    "DiagramClass",
    "ElementInfo",
    "EngineFault",
    "Finding",
    "Pattern",
    "Predicate",
    "Receipt",
    "Refused",
    "Rule",
    "SelectionDict",
    "SilentExclusion",
    "and_",
    "classes",
    "correspondence",
    "define_condition",
    "define_predicate",
    "diagram",
    "each",
    "mermaid_parser",
    "not_",
    "or_",
    "pattern",
    "rules_of",
    "rules_test",
    "silent",
]
