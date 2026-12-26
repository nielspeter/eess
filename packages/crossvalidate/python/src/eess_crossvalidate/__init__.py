"""eess-crossvalidate: two dialects held to each other, written in Python and judged by eess's native engine (ADR-027). Each
function judges where it is called, and raises what it found:

    from eess_crossvalidate import scenario_citations_resolve
    from eess_gherkin import features
    from eess_md import corpus

    stories = corpus(roots=["docs/**"])
    scenario_citations_resolve(stories, features(roots=["specs/**/*.feature"]))

Its functions are generated from eess-crossvalidate's description (`native/api/eess-crossvalidate.json`), which is TypeScript's. Those that
bind a TypeScript project refuse by name, for no rule about one is written in Python. An option you do not want is left out: `None`
is refused where it is written. What eess raises is typed, and re-exported here.

A function of yours that one takes is asked as it judges: `table_er_agree(entity=…)` of each document, an `MdDocument`, whole, and
`scenario_citations_resolve(extract=…)` of each line of prose, once for each text. It answers what its place takes, the entity's
name or `None`, a list of citations (`[]` for a line that cites nothing), of every one it is asked about. What it raises,
`CannotJudge` too, and an answer of another kind end the call with an error that names the function, however the call was to end:
nothing is passed over for it. `KeyboardInterrupt` alone goes through as it is. A citation has its `path` and, where it names a
scenario, its `title`, and no other key: TypeScript takes one with more, and here a key misspelt would cite less."""

from eess.internal import fits

fits("eess-crossvalidate")  # before anything of `eess` this version needs is asked for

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

from eess_crossvalidate._builder import *  # noqa: F403
from eess_crossvalidate._runtime import Corpus as Corpus
from eess_crossvalidate._runtime import FeatureSet as FeatureSet
from eess_crossvalidate._runtime import MdDocument as MdDocument

__all__ = [
    "ArchConfigError",
    "ArchRuleError",
    "ArchWarning",
    "CannotJudge",
    "Condition",
    "ConditionContext",
    "Corpus",
    "EngineFault",
    "ExtractedCitation",
    "FeatureSet",
    "Finding",
    "MdDocument",
    "Pattern",
    "Predicate",
    "Receipt",
    "Refused",
    "Rule",
    "SilentExclusion",
    "TableErAgreeTable",
    "adr_citations_resolve",
    "and_",
    "cited_scenario_sites",
    "define_condition",
    "define_predicate",
    "diagram_matches_code",
    "each",
    "embedded_diagrams_match_code",
    "not_",
    "or_",
    "pattern",
    "rules_of",
    "rules_test",
    "scenario_citations_resolve",
    "scenario_exemptions_current",
    "scenario_test_stats",
    "scenario_tests_resolve",
    "scenarios_covered",
    "silent",
    "table_er_agree",
]
