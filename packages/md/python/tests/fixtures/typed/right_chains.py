"""What each step of eess-md's builder gives, in types (plan 0686, task 82): `tests/test_md_types.py` holds mypy `--strict` to no
error here, and each `assert_type` fails it where a step gives another type. One chain for each thing a rule is about, from its
entry to its terminal; the steps every rule shares are on the first."""

from __future__ import annotations

from collections.abc import Callable, Mapping
from typing import assert_type

from eess_md import (
    AnchorRule,
    AnchorRuleDict,
    CodeBlockParser,
    CodeBlockParserParseOptions,
    CodeBlocks,
    CodeBlocksConditions,
    CodeBlocksFilters,
    CodeBlocksRule,
    CodeBlockVerdict,
    Condition,
    ConditionContext,
    Corpus,
    Docs,
    DocsConditions,
    DocsFilters,
    DocsRule,
    Finding,
    Links,
    LinksConditions,
    LinksFilters,
    LinksRule,
    MdDocument,
    MdCodeBlock,
    MdLink,
    MdLinkBlock,
    MdMention,
    MdMentionLink,
    MdRow,
    MdSection,
    MdSectionElement,
    MentionFix,
    Mentions,
    MentionsConditions,
    MentionsFilters,
    MentionsRule,
    ParsedCodeBlocks,
    Pointers,
    PointersConditions,
    PointersFilters,
    PointersRule,
    Predicate,
    Receipt,
    Rows,
    RowsConditions,
    RowsFilters,
    RowsRule,
    Rule,
    Sections,
    SectionsConditions,
    SectionsFilters,
    SectionsRule,
    SilentExclusion,
    TaskItems,
    TaskItemsConditions,
    TaskItemsFilters,
    TaskItemsRule,
    Terms,
    TermsConditions,
    TermsFilters,
    TermsRule,
    Vocabulary,
    and_,
    are_live,
    code_blocks,
    corpus,
    corpus_from_text,
    define_condition,
    define_predicate,
    each,
    docs,
    fields,
    github_anchors,
    have_title,
    in_documents,
    in_sections,
    links,
    longest_of,
    mentions,
    not_,
    or_,
    parse_code_blocks,
    pattern,
    pointers,
    predicate_have_text_matching,
    reside_in_folder,
    rows,
    rules_of,
    sections,
    sections_with_content,
    silent,
    task_items,
    terms,
    vocabulary,
)
from eess_md.rules.adr import adr_enforcement
from eess_md.rules.ledger import honesty_at_close

c = corpus(roots=["docs/**/*.md"], frozen=("**/done/**",))
assert_type(c, Corpus)
assert_type(corpus_from_text({"a.md": "# A"}, root="/r"), Corpus)

# docs: every step a rule shares with the others, once.
assert_type(docs(c), Docs)
assert_type(docs(c).that(), DocsFilters)
assert_type(docs(c).that().reside_in_folder("docs/adr/**"), DocsFilters)
assert_type(docs(c).that().have_title("A").and_().have_section("B", depth=2, satisfying=sections_with_content()), DocsFilters)
assert_type(docs(c).that().have_title().should(), DocsConditions)
assert_type(docs(c).should().have_title(pattern("^ADR")), DocsRule)
assert_type(docs(c).should().have_title().and_should(), DocsConditions)
assert_type(docs(c).should().have_title().because("why").rule(id="a", docs="https://x"), DocsRule)
assert_type(docs(c).should().have_title().excluding("a.md", pattern("b"), silent("c", "why")).expect_non_empty(), DocsRule)
assert_type(docs(c).should().expect_empty(), DocsRule)
assert_type(docs(c).should().have_title().violations(), Receipt)
assert_type(docs(c).should().have_table(columns=[pattern("x")]).and_should().be_unique_by(lambda d: "x", "title"), DocsRule)
docs(c).should().have_title().check()
docs(c).should().have_field(label="S", forms=["bold", "plain"], region={"section": "A"}, one_of=vocabulary(c, terms=["a"]))
docs(c).should().agree_with_folder(field={"label": "S", "forms": ["bold"]}, groups=[{"values": ["a"], "folders": "rest"}], direction="both")

# Every other thing a rule is about, from its entry to its rule.
assert_type(links(c), Links)
assert_type(links(c).that().are_internal(), LinksFilters)
assert_type(links(c).that().are_internal().should(), LinksConditions)
assert_type(links(c).should().resolve(try_extensions=[".md"], anchor_rule=github_anchors()), LinksRule)
assert_type(links(c).should().resolve().and_should(), LinksConditions)
assert_type(pointers(c), Pointers)
assert_type(pointers(c).that().are_live(), PointersFilters)
assert_type(pointers(c).that().are_live().should(), PointersConditions)
assert_type(pointers(c).should().resolve(paths="exact"), PointersRule)
assert_type(mentions(c, pattern=pattern("x"), resolve={"try_index": "index.md"}), Mentions)
assert_type(mentions(c, pattern=pattern("x")).that().reside_in_file("a.md"), MentionsFilters)
assert_type(mentions(c, pattern=pattern("x")).should(), MentionsConditions)
assert_type(mentions(c, pattern=pattern("x")).should().be_linked(), MentionsRule)
assert_type(rows(c, columns={"name": pattern("^Name$")}), Rows)
assert_type(rows(c, columns={"name": pattern("^Name$")}).that(), RowsFilters)
assert_type(rows(c, columns={"name": pattern("^Name$")}).should(), RowsConditions)
assert_type(rows(c, columns={"name": pattern("^Name$")}).should().not_exist(), RowsRule)
assert_type(sections(c), Sections)
assert_type(sections(c).that().are_named("A"), SectionsFilters)
assert_type(sections(c).should(), SectionsConditions)
assert_type(sections(c).should().have_content(), SectionsRule)
assert_type(task_items(c, marks={"~": "open"}), TaskItems)
assert_type(task_items(c).that().are_open(), TaskItemsFilters)
assert_type(task_items(c).should(), TaskItemsConditions)
assert_type(task_items(c).should().have_text_matching(pattern("x")), TaskItemsRule)
assert_type(terms(c, label=pattern("Owner:")), Terms)
assert_type(fields(c, label="Status", forms=["bold"]), Terms)
assert_type(terms(c, label=pattern("Owner:")).that(), TermsFilters)
assert_type(terms(c, label=pattern("Owner:")).should(), TermsConditions)
assert_type(terms(c, label=pattern("Owner:")).should().resolve_against(pattern("a")), TermsRule)

# The values: a function of the author's is given what the element is, and what it answers is held to.


def verdict(text: str) -> CodeBlockVerdict:
    if text.startswith("graph"):
        return {"outcome": "valid"}
    if text.startswith("grap"):
        return {"outcome": "invalid", "message": "no keyword", "line": None, "remedy": "write `graph`"}
    return {"outcome": "unrecognised", "message": text, "remedy": "name the diagram"}


def read(texts: list[str], options: CodeBlockParserParseOptions) -> list[CodeBlockVerdict]:
    return [verdict(text) for text in texts][: options["budget_ms"]]


parser: CodeBlockParser = {"name": "p", "version": "1", "canaries": [{"text": "x", "expect": "invalid"}], "parse": read}
parsed = parse_code_blocks(c, language="mermaid", parser=parser, budget={"per_block_ms": 5})
assert_type(parsed, ParsedCodeBlocks)
assert_type(code_blocks(parsed), CodeBlocks)
assert_type(code_blocks(parsed).that().reside_in_file("a.md"), CodeBlocksFilters)
assert_type(code_blocks(parsed).should(), CodeBlocksConditions)
assert_type(code_blocks(parsed).should().parse(), CodeBlocksRule)
assert_type(vocabulary(c, from_headings={"files": "a/**", "depth": 2}), Vocabulary)
assert_type(github_anchors(), AnchorRule)
assert_type(longest_of(["a"]), Callable[[str], str])
assert_type(silent("x", "why"), SilentExclusion)
mine: AnchorRuleDict = {"name": "mine", "ids": lambda headings: headings, "keeps_html_anchor": lambda element, attribute: False}
links(c).should().resolve(anchor_rule=mine)
records: MentionFix[str] = {
    "records": {"elements": ["a"], "label": "records", "identify": lambda record: {"name": record}},
    "key": {"mention": lambda mention: None, "record": lambda record: record},
    "target": lambda record: record, "foreign": pattern("(?!)")}
mentions(c, pattern=pattern("x")).should().be_linked(fix=records)

# A predicate of documents is one of documents alone until it is lifted, and then of anything that lies in one.
assert_type(are_live(), Predicate[MdDocument])
assert_type(and_(are_live(), not_(reside_in_folder("x"))), Predicate[MdDocument])
assert_type(sections_with_content(), Predicate[MdSectionElement])
links(c).that().satisfy(in_documents(or_(are_live(), reside_in_folder("x"))))
rows(c, columns={"name": pattern("x")}).that().satisfy(in_sections(sections_with_content())).and_().satisfy(predicate_have_text_matching(pattern("x")))


def about(link: MdLink) -> bool:
    return True


def judged(found: list[MdLink], context: ConditionContext) -> list[Finding]:
    return [] if context["rule"] else []


assert_type(define_predicate("about", about), Predicate[MdLink])
assert_type(define_condition("judged", judged), Condition[MdLink])
assert_type(links(c).that().satisfy(define_predicate("about", about)).should().satisfy(define_condition("judged", judged)), LinksRule)
assert_type(docs(c).should().satisfy(have_title("A")), DocsRule)

# The presets judge as they are called.
assert_type(adr_enforcement(c, report="return", overrides={"adr/valid-tiers": "off"}), Receipt)
assert_type(honesty_at_close(c, states=["Draft", "Done"], terminal_states=["Done"]), Receipt)

RULES: list[Rule] = [docs(c).should().have_title(), links(c).should().resolve()]
assert_type(rules_of(RULES), list[Rule])
mention: Predicate[MdMention] = in_documents(are_live())


def reads(link: MdLink, section: MdSectionElement, row: MdRow, mention: MdMention) -> None:
    """What a function of the author's is handed, field by field (plan 0686, task 83)."""
    assert_type(link.doc.rel_path, str)
    assert_type(link.doc.text, str)
    assert_type(link.doc.sections, tuple[MdSection, ...])
    assert_type(link.doc.code_blocks, tuple[MdCodeBlock, ...])
    assert_type(link.block_path, tuple[MdLinkBlock, ...] | None)
    assert_type(section.depth, int)
    assert_type(row.table.rows, tuple[tuple[str, ...], ...])
    assert_type(mention.groups, Mapping[str, str])
    assert_type(mention.link, MdMentionLink | None)


in_docs: Predicate[MdLink] = define_predicate("are in docs", lambda link: link.doc.rel_path.startswith("docs/"))
assert_type(links(c).that().satisfy(in_docs).should().satisfy(define_condition("be deep", each(lambda link: bool(link.section_path), "is not"))), LinksRule)

# A side of a `correspondence()`: what the filters admit, each the dialect's own record (plan 1075).
from eess_md import ElementInfo, SelectionDict  # noqa: E402


def as_a_side(one: MdLink) -> ElementInfo:
    return {"name": one.url}


assert_type(links(c).select(label="element", identify=as_a_side), SelectionDict[MdLink])
assert_type(links(c).that().select(label="element", identify=lambda one: {"name": one.url, "file": "a", "line": 1}), SelectionDict[MdLink])
