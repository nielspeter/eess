"""eess-md: rules about a corpus of Markdown, written in Python and judged by eess's native engine (ADR-027). A rule reads as it
is meant, and is judged by its terminal:

    from eess_md import corpus, links

    c = corpus(roots=["docs/**/*.md"])
    links(c).that().are_internal().should().resolve().check()

The builder is generated from eess-md's description (`native/api/eess-md.json`), which is TypeScript's: a rule means the same in
both languages. An option you do not want is left out: `None` is refused where it is written, for a rule whose option was lost
would judge something else than you wrote. What eess raises is typed, and re-exported here. A list that has eess-py's rules as
well is a `list[Rule]` of this package's `Rule`, which is every dialect's; `eess_py.Rule` is eess-py's alone."""

from eess.internal import fits

fits("eess-md")  # before anything of `eess` this version needs is asked for

from eess import ArchConfigError as ArchConfigError
from eess import ArchRuleError as ArchRuleError
from eess import ArchWarning as ArchWarning
from eess import CannotJudge as CannotJudge
from eess import Condition as Condition
from eess import ConditionContext as ConditionContext
from eess import EngineFault as EngineFault
from eess import Finding as Finding
from eess import Pattern as Pattern
from eess import Predicate as Predicate
from eess import Receipt as Receipt
from eess import Refused as Refused
from eess import Rule as Rule
from eess import SilentExclusion as SilentExclusion
from eess import and_ as and_
from eess import define_condition as define_condition
from eess import define_predicate as define_predicate
from eess import each as each
from eess import not_ as not_
from eess import or_ as or_
from eess import pattern as pattern
from eess import rules_of as rules_of
from eess import rules_test as rules_test
from eess import silent as silent

from eess_md._builder import *  # noqa: F403
from eess_md._builder import __all__ as _built
from eess_md._runtime import AnchorRule as AnchorRule
from eess_md._runtime import Corpus as Corpus
from eess_md._runtime import ParsedCodeBlocks as ParsedCodeBlocks
from eess_md._runtime import Vocabulary as Vocabulary

__all__ = [
    *_built,
    "AnchorRule",
    "ArchConfigError",
    "ArchRuleError",
    "ArchWarning",
    "CannotJudge",
    "Condition",
    "ConditionContext",
    "Corpus",
    "EngineFault",
    "Finding",
    "ParsedCodeBlocks",
    "Pattern",
    "Predicate",
    "Receipt",
    "Refused",
    "Rule",
    "SilentExclusion",
    "Vocabulary",
    "and_",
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
