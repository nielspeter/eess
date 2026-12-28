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

from eess_md._builder import *  # noqa: F403
from eess_md._runtime import AnchorRule as AnchorRule
from eess_md._runtime import Corpus as Corpus
from eess_md._runtime import ParsedCodeBlocks as ParsedCodeBlocks
from eess_md._runtime import Vocabulary as Vocabulary

__all__ = [
    "AgreeWithFolderField",
    "AnchorRule",
    "AnchorRuleDict",
    "ArchConfigError",
    "ArchRuleError",
    "ArchWarning",
    "CannotJudge",
    "CodeBlockBudget",
    "CodeBlockCanary",
    "CodeBlockParser",
    "CodeBlockParserParseOptions",
    "CodeBlockVerdict",
    "CodeBlockVerdictInvalid",
    "CodeBlockVerdictUnrecognised",
    "CodeBlockVerdictValid",
    "CodeBlocks",
    "CodeBlocksConditions",
    "CodeBlocksFilters",
    "CodeBlocksRule",
    "Condition",
    "ConditionContext",
    "Corpus",
    "Correspondence",
    "CorrespondenceConditions",
    "CorrespondenceKeyBy",
    "CorrespondenceRule",
    "CorrespondenceSuggest",
    "Docs",
    "DocsConditions",
    "DocsFilters",
    "DocsRule",
    "ElementInfo",
    "EngineFault",
    "FieldRegion",
    "Finding",
    "FolderGroup",
    "FragmentVerdict",
    "FragmentVerdictColumn",
    "FragmentVerdictUncounted",
    "LinkResolve",
    "LinkTarget",
    "Links",
    "LinksConditions",
    "LinksFilters",
    "LinksRule",
    "MdCodeBlock",
    "MdDocument",
    "MdLink",
    "MdLinkBlock",
    "MdLinkDefinition",
    "MdMention",
    "MdMentionLink",
    "MdMentionSpan",
    "MdPointer",
    "MdRow",
    "MdSection",
    "MdSectionElement",
    "MdTable",
    "MdTaskItem",
    "MdTerm",
    "MentionFix",
    "MentionFixKey",
    "Mentions",
    "MentionsConditions",
    "MentionsFilters",
    "MentionsRule",
    "ParsedCodeBlock",
    "ParsedCodeBlockVerdict",
    "ParsedCodeBlocks",
    "Pattern",
    "Pointers",
    "PointersConditions",
    "PointersFilters",
    "PointersRule",
    "Predicate",
    "Receipt",
    "Refused",
    "Rows",
    "RowsConditions",
    "RowsFilters",
    "RowsRule",
    "Rule",
    "Sections",
    "SectionsConditions",
    "SectionsFilters",
    "SectionsRule",
    "SelectionDict",
    "SilentExclusion",
    "TaskItems",
    "TaskItemsConditions",
    "TaskItemsFilters",
    "TaskItemsRule",
    "Terms",
    "TermsConditions",
    "TermsFilters",
    "TermsRule",
    "Vocabulary",
    "VocabularyFromHeadings",
    "and_",
    "are_frozen",
    "are_in_title_links",
    "are_linked",
    "are_live",
    "are_self_mentions",
    "code_blocks",
    "corpus",
    "corpus_from_text",
    "correspondence",
    "define_condition",
    "define_predicate",
    "docs",
    "each",
    "fields",
    "github_anchors",
    "have_name_matching",
    "have_section",
    "have_table",
    "have_table_rows_satisfying",
    "have_title",
    "in_documents",
    "in_sections",
    "links",
    "longest_of",
    "mentions",
    "not_",
    "or_",
    "parse_code_blocks",
    "pattern",
    "pointers",
    "predicate_have_field",
    "predicate_have_section",
    "predicate_have_text_matching",
    "reside_in_file",
    "reside_in_folder",
    "rows",
    "rules_of",
    "rules_test",
    "sections",
    "sections_at_depth",
    "sections_in_section",
    "sections_named",
    "sections_with_code_block",
    "sections_with_code_pointer",
    "sections_with_content",
    "sections_with_link",
    "sections_with_list_item",
    "sections_with_subsection",
    "silent",
    "task_items",
    "terms",
    "until_delimiter",
    "vocabulary",
]
