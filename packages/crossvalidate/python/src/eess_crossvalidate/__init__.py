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

`correspondence()` is the kernel's own rule, and the one this package is named for: two selections held to each other, each
identified by a function of yours, as `correspondence(left=rows, right=adrs).should().be_complete()`. A selection is a dict of
its `elements`, its `label` and `identify` (`SelectionDict`): a list of your own is one, and `files(glob="adr/*.md", label="ADR
file", identify=…)` makes one of the files a glob names, and the `select(label=…, identify=…)` of a rule of eess-md, eess-gherkin or
eess-mermaid one of the elements its filters admit. It is a rule like any other: it is judged by `check()`, or in `RULES`.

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

from eess_crossvalidate._builder import *  # noqa: F403
from eess_crossvalidate._files import FileEntry as FileEntry
from eess_crossvalidate._files import files as files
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
    "Correspondence",
    "CorrespondenceConditions",
    "CorrespondenceKeyBy",
    "CorrespondenceRule",
    "CorrespondenceSuggest",
    "ElementInfo",
    "EngineFault",
    "ExtractedCitation",
    "FeatureSet",
    "FileEntry",
    "Finding",
    "MdDocument",
    "Pattern",
    "Predicate",
    "Receipt",
    "Refused",
    "Rule",
    "SelectionDict",
    "SilentExclusion",
    "TableErAgreeTable",
    "adr_citations_resolve",
    "and_",
    "cited_scenario_sites",
    "correspondence",
    "define_condition",
    "define_predicate",
    "diagram_matches_code",
    "each",
    "embedded_diagrams_match_code",
    "files",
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
