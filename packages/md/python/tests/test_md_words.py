"""What eess-md says to who writes its rules in Python is said in Python's words (plan 0686, tasks 82 and 114): each sentence that names a
step, an option or a value is brought about as an author would, and read. None of them holds a name as only the plan and TypeScript
write it, which is asked of every sentence here and not of the one a case expects."""

from __future__ import annotations

import pathlib
import re
import textwrap
import warnings
from collections.abc import Callable
from typing import Any

import eess_binding
import pytest

from eess.internal import Terminals
from eess_md import (
    ArchConfigError,
    ArchRuleError,
    Receipt,
    Refused,
    _steps,
    corpus,
    corpus_from_text,
    define_condition,
    docs,
    fields,
    have_name_matching,
    in_documents,
    in_sections,
    links,
    mentions,
    pattern,
    pointers,
    rows,
    sections,
    sections_at_depth,
    task_items,
    terms,
)
from eess_md.rules.adr import adr_enforcement
from eess_md.rules.ledger import honesty_at_close

#: The names that Python writes in another way: the plan's, as TypeScript writes them; and what no project of Python's has.
THEIRS = re.compile(rf"\b(?:{'|'.join(sorted({*(name for name, ours in _steps.SPELLING.items() if name != ours), 'collectResult', 'tsconfig'}))})\b")

FILES = {
    "docs/a.md": "# A\n\n**Status:** Open\n\n[b](b.md#nowhere)\n[folder](sub/)\n\n- [ ] one\n- [-] two\n",
    "docs/b.md": "# B\n\n## Status\n\n**Status:** Open\n",
    "docs/sub/c.md": "# C\n",
    "docs/old/d.md": "# D\n",
}


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture
def folder(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    for name, text in FILES.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(textwrap.dedent(text), encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    return tmp_path


def said(what: Callable[[], object]) -> str:
    """All an author reads of what `what` does: what it raises, its notes, each finding with its remedy, and what it warns."""
    told: list[str] = []
    with warnings.catch_warnings(record=True) as warned:
        warnings.simplefilter("always")
        try:
            made = what()
            for found in made.violations() if isinstance(made, Terminals) else made if isinstance(made, Receipt) else []:
                told += [str(each) for each in (found.rule, found.element, found.message, found.suggestion)]
        except (ArchConfigError, ArchRuleError, Refused, TypeError) as raised:
            told += [str(raised), *getattr(raised, "__notes__", [])]
    return "\n".join([*told, *(str(each.message) for each in warned)])


def everything() -> Any:
    return corpus(roots=["docs/**"], frozen=["docs/old/**"])


def nothing() -> Any:
    return corpus(roots=["nowhere/**"], expect_empty_roots=["nowhere/**"])


VALUE = pattern(r"(?<value>\w+)")
BOLD: Any = {"label": "Status", "forms": ["bold"]}
WAIVED = "# 1\n\nState: Done\n\n<!-- eess-exclude ledger/silent-open-box: owed elsewhere -->\n- [ ] one\n"
FOLDERS: Any = [{"values": ["Open"], "folders": ["docs/*.md"]}]
UNTYPED: Any = "no pattern"

#: What an author writes, and what is said of it, by the sentence.
CASES: dict[str, tuple[Callable[[], object], str]] = {
    "a root that holds nothing": (lambda: corpus(roots=["docs/**", "nowhere/**"]), "expect_empty_roots"),
    "a frozen glob that marks nothing": (lambda: corpus(roots=["docs/**"], frozen=["nowhere/**"]), "expect_empty_frozen"),
    "a selection that is empty": (lambda: docs(everything()).that().have_name_matching(pattern("^zzz$")).should().have_title(), ".expect_empty()"),
    "a scope of documents that is dead": (
        lambda: links(everything()).that().satisfy(in_documents(have_name_matching(pattern("^zzz$")))).should().resolve(), "in_documents("),
    "a scope of sections that is dead": (
        lambda: links(everything()).that().satisfy(in_sections(sections_at_depth(6))).should().resolve(), "in_sections("),
    "a region that is none": (
        lambda: docs(everything()).should().have_field(**BOLD, region=UNTYPED), """`region` takes "header" or a dict of `section` and `depth`"""),
    "a depth that is none": (
        lambda: docs(everything()).should().have_section("Status", depth=9), "have_section: depth must be an integer from 1 to 6"),
    "a region whose depth is none": (
        lambda: docs(everything()).that().have_field(**BOLD, region={"section": "Status", "depth": 9}), "have_field: depth must be"),
    "a field outside the header": (
        lambda: docs(everything()).should().have_field(**BOLD, region="header"), """outside the header (region="header")"""),
    "groups that are none": (
        lambda: docs(everything()).should().agree_with_folder(field=BOLD, groups=[], direction="both"), "agree_with_folder: groups is empty"),
    "a value in a folder that is not its own": (
        lambda: docs(everything()).should().agree_with_folder(
            field=BOLD, groups=[{"values": ["Open"], "folders": ["docs/sub/**"]}], direction="both"), "belongs in docs/sub/**"),
    "a path without its group": (
        lambda: docs(everything()).should().agree_with_path(path=pattern("x"), title=VALUE), "agree_with_path: path /x/ has no named group"),
    "a path that is not read": (
        lambda: docs(everything()).should().agree_with_path(path=pattern(r"^zz(?<value>\d)"), title=VALUE), "agree_with_path → "),
    "a mark in a state that is none": (
        lambda: task_items(everything(), marks={"-": UNTYPED}), """`marks['-']` takes "done", "open" or "unjudged", and was given"""),
    "a mark that is not declared": (
        lambda: task_items(everything()).should().not_exist(), """passed to task_items() or honesty_at_close(): {"-": "open"}"""),
    "mentions read without their backticks": (
        lambda: mentions(everything(), pattern=pattern(r"(?<path>\S+)")).should().appear_in_the_cited_file(),
        "write mentions(corpus, pattern=…, keep_backticks=True)"),
    "a pattern that matches everywhere": (lambda: mentions(everything(), pattern=pattern("x*")), "mentions: the pattern /x*/ matches the empty"),
    "a fragment that is nowhere": (lambda: links(everything()).should().resolve(), "pass its rule as `anchor_rule`"),
    "a link to a folder": (lambda: links(everything()).should().resolve(), "runs with resolve_directories off"),
    "a link that nothing links back": (
        lambda: links(everything()).that().have_live_targets().should().be_linked_back(), "does not link back"),
    "external roots of texts": (
        lambda: pointers(corpus_from_text({"a.md": "# A\n"})).should().resolve(external_roots=["src"]),
        "pointers().resolve(external_roots=…) over a corpus built by corpus_from_text"),
    "a vocabulary of states that is half": (
        lambda: honesty_at_close(everything(), states=["Open"]), "`states` without `terminal_states`"),
    "a label that is empty": (lambda: honesty_at_close(everything(), label=""), """e.g. label="Status"."""),
    "a waiver of a rule that is a preset's": (
        lambda: honesty_at_close(corpus_from_text({"plans/completed/1.md": WAIVED}), report="return"),
        "If one was meant for this rule, clear what it finds: it is a rule of honesty_at_close(), which no comment excludes;"),
    "a preset over a folder of nothing": (lambda: adr_enforcement(everything(), dir="nowhere/**"), "expect_empty"),
    "a rule over a corpus that holds nothing": (lambda: docs(nothing()).should().have_title(), "roots that hold no file"),
    "a preset over a corpus that holds nothing": (lambda: adr_enforcement(nothing()), "the project, its roots, or the glob"),
    "a value of another type": (lambda: docs(everything()).that().have_name_matching(UNTYPED).should().have_title(), 'write `pattern(r"no pattern")`'),
    "fields that are none": (lambda: fields(everything(), label="Nothing", forms=["bold"]).should().resolve_against(pattern("x")), ".expect_empty()"),
}


#: A rule of each entry, over a document that holds nothing of what it selects. `code_blocks()` asks for a parser, which is refused by
#: name until an author's own functions are called (plan 0686, task 117).
EMPTY: dict[str, Callable[[Any], Terminals]] = {
    "links": lambda c: links(c).should().resolve(),
    "docs": lambda c: docs(c).that().have_name_matching(pattern("^zzz$")).should().have_title(),
    "sections": lambda c: sections(c).that().are_at_depth(6).should().have_table(columns=[pattern(".")]),
    "pointers": lambda c: pointers(c).should().resolve(),
    "task_items": lambda c: task_items(c).should().have_text_matching(pattern("x")),
    "mentions": lambda c: mentions(c, pattern=pattern("zzz")).should().be_linked(),
    "terms": lambda c: terms(c, label=pattern("^zzz$")).should().resolve_against(pattern("x")),
    "fields": lambda c: fields(c, **BOLD).should().resolve_against(pattern("x")),
    "rows": lambda c: rows(c, columns={"name": pattern("^zzz$")}).should().satisfy(define_condition("hold", lambda found, context: [])),
}


@pytest.mark.parametrize("entry", EMPTY)
def test_a_rule_of_each_entry_is_told_to_declare_an_empty_selection_in_pythons_words(entry: str) -> None:
    told = said(lambda: EMPTY[entry](corpus_from_text({"a.md": "# A\n"}, root="/words")))
    assert "declare it with .expect_empty()" in told and not THEIRS.findall(told), told


@pytest.mark.parametrize("case", CASES)
def test_what_is_said_names_each_thing_as_python_writes_it(case: str, folder: pathlib.Path) -> None:
    what, expected = CASES[case]
    told = said(what)
    print(told)
    assert expected in told
    assert not THEIRS.findall(told), told
