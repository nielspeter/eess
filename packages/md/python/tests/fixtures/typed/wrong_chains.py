"""Chains that are wrong, each on a line of its own with the error mypy `--strict` must give it (plan 0686, task 82), whole: a chain
refused for another reason than its own proves nothing. `tests/test_md_types.py` holds the errors of this file to these comments,
none more and none less, and then runs each chain: where no type checker is used, it is refused there too, but where it says so."""

from __future__ import annotations

from typing import assert_type

from eess_md import (
    DocsRule,
    and_,
    are_live,
    corpus,
    define_condition,
    define_predicate,
    docs,
    fields,
    have_title,
    links,
    mentions,
    parse_code_blocks,
    pattern,
    pointers,
    rows,
    sections,
    sections_with_content,
    task_items,
    terms,
    vocabulary,
)
from eess_md.rules.adr import adr_enforcement

c = corpus(roots=["docs/**/*.md"])

# A step where it does not stand.
docs(c).should().reside_in_folder("docs/**")  # E: "DocsConditions" has no attribute "reside_in_folder"  [attr-defined]
docs(c).that().reside_in_folder("docs/**").have_table(columns=[pattern("x")])  # E: "DocsFilters" has no attribute "have_table"; maybe "have_title"?  [attr-defined]
docs(c).that().reside_in_folder("docs/**").check()  # E: "DocsFilters" has no attribute "check"  [attr-defined]
docs(c).that().reside_in_folder("docs/**").rule(id="x")  # E: "DocsFilters" has no attribute "rule"  [attr-defined]
docs(c).should().have_title().have_table(columns=[pattern("x")])  # E: "DocsRule" has no attribute "have_table"  [attr-defined]
links(c).should().are_internal()  # E: "LinksConditions" has no attribute "are_internal"  [attr-defined]
links(c).that().are_internal().that()  # E: "LinksFilters" has no attribute "that"  [attr-defined]
mentions(c, pattern=pattern("x")).that().be_linked()  # E: "MentionsFilters" has no attribute "be_linked"  [attr-defined]
sections(c).that().are_named("A").not_exist()  # E: "SectionsFilters" has no attribute "not_exist"  [attr-defined]
task_items(c).should().are_open()  # E: "TaskItemsConditions" has no attribute "are_open"  [attr-defined]
terms(c, label=pattern("x")).that().resolve_against(pattern("a"))  # E: "TermsFilters" has no attribute "resolve_against"  [attr-defined]
pointers(c).that().resolve()  # E: "PointersFilters" has no attribute "resolve"  [attr-defined]
rows(c, columns={"a": pattern("x")}).should().should()  # E: "RowsConditions" has no attribute "should"  [attr-defined]
# An argument of another form.
docs("docs/**")  # E: Argument 1 to "docs" has incompatible type "str"; expected "Corpus"  [arg-type]
docs(c).should().have_section("A", depth="2")  # E: Argument "depth" to "have_section" of "DocsConditions" has incompatible type "str"; expected "int"  [arg-type]
docs(c).should().have_section("A", depth=None)  # E: Argument "depth" to "have_section" of "DocsConditions" has incompatible type "None"; expected "int"  [arg-type]
docs(c).should().have_section(name="A")  # E: Unexpected keyword argument "name" for "have_section" of "DocsConditions"  [call-arg]
docs(c).should().have_section("A", 2)  # E: Too many positional arguments for "have_section" of "DocsConditions"  [call-arg]
docs(c).should().have_table()  # E: Missing named argument "columns" for "have_table" of "DocsConditions"  [call-arg]
docs(c).should().have_table(columns=["x"])  # E: List item 0 has incompatible type "str"; expected "Pattern"  [list-item]
links(c).should().resolve(try_extensions=".md")  # E: Argument "try_extensions" to "resolve" of "LinksConditions" has incompatible type "str"; expected "list[str] | tuple[str, ...]"  [arg-type]
links(c).should().resolve(tryExtensions=[".md"])  # E: Unexpected keyword argument "tryExtensions" for "resolve" of "LinksConditions"; did you mean "try_extensions"?  [call-arg]
fields(c, label="S", forms=["bolt"])  # E: List item 0 has incompatible type "Literal['bolt']"; expected "Literal['bold', 'bold-line', 'heading', 'plain']"  [list-item]
fields(c, label="S", forms=["bold"], region="footer")  # E: Argument "region" to "fields" has incompatible type "Literal['footer']"; expected "Literal['header'] | FieldRegion"  [arg-type]
fields(c, label="S", forms=["bold"], region={"section": "A", "dept": 2})  # E: Argument "region" to "fields" has incompatible type "dict[str, object]"; expected "Literal['header'] | FieldRegion"  [arg-type]
fields(c, label="S")  # E: Missing named argument "forms" for "fields"  [call-arg]
mentions(c, pattern="x")  # E: Argument "pattern" to "mentions" has incompatible type "str"; expected "Pattern"  [arg-type]
task_items(c, marks={"~": "opn"})  # E: Dict entry 0 has incompatible type "str": "Literal['opn']"; expected "str": "Literal['done', 'open', 'unjudged']"  [dict-item]
vocabulary(c)  # E: No overload variant of "vocabulary" matches argument type "Corpus"  [call-overload]
links(c).should().resolve(anchor_rule={"name": "x"})  # E: Argument "anchor_rule" to "resolve" of "LinksConditions" has incompatible type "dict[str, str]"; expected "AnchorRule | AnchorRuleDict"  [arg-type]
docs(c).should().have_title().rule("my-id")  # E: No overload variant of "rule" of "Rule" matches argument type "str"  [call-overload]
docs(c).should().have_title().excluding(3)  # E: Argument 1 to "excluding" of "Rule" has incompatible type "int"; expected "str | Pattern | SilentExclusion"  [arg-type]
parse_code_blocks(c, language="m", parser={"name": "p", "version": "1", "canaries": [{"text": "x", "expect": "invalid"}], "parse": lambda texts, options: [{"valid": True}]})  # E: List item 0 has incompatible type "dict[str, bool]"; expected "CodeBlockVerdictValid | CodeBlockVerdictInvalid | CodeBlockVerdictUnrecognised"  [list-item]
adr_enforcement(c, report="throw")  # E: Argument "report" to "adr_enforcement" has incompatible type "Literal['throw']"; expected "Literal['return', 'raise', 'warn']"  [arg-type]
# A predicate where a condition stands, a condition where a predicate does, and one of another element.
docs(c).that().satisfy(have_title("A"))  # E: Argument 1 to "satisfy" of "DocsFilters" has incompatible type "Condition[MdDocument]"; expected "Predicate[MdDocument]"  [arg-type]
docs(c).should().satisfy(are_live())  # E: Argument 1 to "satisfy" of "DocsConditions" has incompatible type "Predicate[MdDocument]"; expected "Condition[MdDocument]"  [arg-type]
docs(c).that().satisfy(lambda d: True)  # E: Argument 1 to "satisfy" of "DocsFilters" has incompatible type "Callable[[Any], bool]"; expected "Predicate[MdDocument]"  [arg-type]
and_()  # E: Too few arguments for "and_"  [call-arg]
and_(are_live(), "x")  # E: Argument 2 to "and_" has incompatible type "str"; expected "Predicate[MdDocument]"  [arg-type]
define_predicate("x")  # E: Too few arguments for "define_predicate"  [call-arg]
define_condition("x", "y")  # E: Argument 2 to "define_condition" has incompatible type "str"; expected "Each[Never] | Callable[[list[Never], ConditionContext], list[Finding]]"  [arg-type]
docs(c).that().satisfy(sections_with_content())  # E: Argument 1 to "satisfy" of "DocsFilters" has incompatible type "Predicate[MdSectionElement]"; expected "Predicate[MdDocument]"  [arg-type]
assert_type(docs(c).that(), DocsRule)  # E: Expression is of type "DocsFilters", not "DocsRule"  [assert-type]
docs(c).that().satisfy(define_predicate("have a tree", lambda d: d.root is None))  # E: "MdDocument" has no attribute "root"  [attr-defined]
links(c).that().satisfy(define_predicate("are deep", lambda link: link.depth > 1))  # E: "MdLink" has no attribute "depth"  [attr-defined]
links(c).should().select(label="element", identify=lambda one: {"name": "x"})  # E: "LinksConditions" has no attribute "select"  [attr-defined]
links(c).select(label="element")  # E: Missing named argument "identify" for "select" of "LinksFilters"  [call-arg]
