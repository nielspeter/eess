"""eess: architecture rules judged by eess's native engine. This is its kernel's Python half (plan 0686, task 82), what
`@nielspeter/eess` is in TypeScript: what every dialect's rules raise, warn and return. A rule file asks its dialect
(`from eess_py import …`), which re-exports what it needs of this, and installs it; a dialect is built on `eess.internal`."""

from eess._versions import fits as _fits

_fits("eess", on="eess-binding")

from eess._builder import ConditionContext as ConditionContext
from eess._builder import Correspondence as Correspondence
from eess._builder import CorrespondenceConditions as CorrespondenceConditions
from eess._builder import CorrespondenceKeyBy as CorrespondenceKeyBy
from eess._builder import CorrespondenceRule as CorrespondenceRule
from eess._builder import CorrespondenceSuggest as CorrespondenceSuggest
from eess._builder import ElementInfo as ElementInfo
from eess._builder import Rule as Rule
from eess._builder import SelectionDict as SelectionDict
from eess._builder import and_ as and_
from eess._builder import correspondence as correspondence
from eess._builder import not_ as not_
from eess._builder import or_ as or_
from eess._builder import silent as silent
from eess._functions import CannotJudge as CannotJudge
from eess._refusals import ArchConfigError as ArchConfigError
from eess._refusals import ArchRuleError as ArchRuleError
from eess._refusals import EngineFault as EngineFault
from eess._refusals import Finding as Finding
from eess._refusals import Receipt as Receipt
from eess._refusals import Refused as Refused
from eess._runtime import ArchWarning as ArchWarning
from eess._runtime import Pattern as Pattern
from eess._runtime import pattern as pattern
from eess._runtime import rules_of as rules_of
from eess._runtime import rules_test as rules_test
from eess._values import Condition as Condition
from eess._values import Predicate as Predicate
from eess._values import SilentExclusion as SilentExclusion
from eess._values import define_condition as define_condition
from eess._values import define_predicate as define_predicate
from eess._values import each as each

__all__ = [
    "ArchConfigError",
    "ArchRuleError",
    "ArchWarning",
    "CannotJudge",
    "Condition",
    "ConditionContext",
    "Correspondence",
    "CorrespondenceConditions",
    "CorrespondenceKeyBy",
    "CorrespondenceRule",
    "CorrespondenceSuggest",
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
    "correspondence",
    "define_condition",
    "define_predicate",
    "each",
    "not_",
    "or_",
    "pattern",
    "rules_of",
    "rules_test",
    "silent",
]

# Where an author finds them, and so what a traceback and pytest's summary call them: not the file they are written in.
for _public in (ArchConfigError, ArchRuleError, EngineFault, Refused, ArchWarning, CannotJudge):
    _public.__module__ = __name__
