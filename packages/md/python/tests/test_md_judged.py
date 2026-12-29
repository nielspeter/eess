"""eess-md's rules judged from Python (plan 0686, task 82): what a rule finds, on which corpus it is judged, and what a run counts of
it. Each verdict is asked through `rule.check()`, `rule.violations()` or `eess check`, as an author asks it, but where a test says
why it cannot be."""

from __future__ import annotations

import copy
import gc
import json
import os
import pathlib
import pickle
import re
import subprocess
import sys
import textwrap
import threading
from collections.abc import Callable
from typing import Any

import eess_binding
import pytest

from eess import _engine as every_dialects
from eess.internal import asked
from eess_md import (
    ArchConfigError,
    ArchRuleError,
    ArchWarning,
    Corpus,
    EngineFault,
    Refused,
    Rule,
    _runtime,
    are_frozen,
    code_blocks,
    corpus,
    corpus_from_text,
    define_condition,
    define_predicate,
    docs,
    fields,
    in_documents,
    links,
    mentions,
    parse_code_blocks,
    pattern,
    pointers,
    predicate_have_section,
    rows,
    silent,
    terms,
    vocabulary,
)
from eess_md.rules.adr import adr_enforcement
from eess_md.rules.ledger import honesty_at_close


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


def write(folder: pathlib.Path, files: dict[str, str]) -> None:
    for name, text in files.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(textwrap.dedent(text), encoding="utf-8")


@pytest.fixture
def docs_folder(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    """A folder of documents, run from: one link of theirs is broken."""
    write(tmp_path, {"docs/a.md": "# A\n\n[b](b.md)\n[c](c.md)\n", "docs/b.md": "# B\n"})
    monkeypatch.chdir(tmp_path)
    return tmp_path


# ---- a verdict ----------------------------------------------------------------------------------------------------------------------


def test_a_rule_that_fails_says_what_and_where(docs_folder: pathlib.Path) -> None:
    rule = links(corpus(roots=["docs/**"])).should().resolve().rule(id="docs/links", because="a reader follows them")
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    (one,) = failed.value.violations
    assert (one.file, one.line, one.rule_id, one.because) == (str(docs_folder / "docs/a.md"), 4, "docs/links", "a reader follows them")
    assert "c.md" in one.message and "docs/a.md:4" in str(failed.value)
    found = rule.violations()
    assert found == [one] and found.examined == 2
    with pytest.warns(ArchWarning, match="c.md"):
        rule.warn()


def test_a_rule_over_nothing_fails_as_a_warning_too(docs_folder: pathlib.Path) -> None:
    c = corpus(roots=["docs/**"])
    for rule in (docs(c).that().reside_in_folder("gone/**").should().have_title(), docs(corpus(roots=[])).should().have_title()):
        for terminal in (rule.warn, rule.check):
            with pytest.raises(ArchRuleError, match="zero units"):
                terminal()
        (one,) = rule.violations()
        assert "zero units" in one.message


def test_a_rule_that_holds_says_nothing_and_what_it_examined(docs_folder: pathlib.Path, capfd: pytest.CaptureFixture[str]) -> None:
    rule = docs(corpus(roots=["docs/**"])).should().have_title()
    assert rule.check() is None  # type: ignore[func-returns-value]
    assert rule.violations() == [] and rule.violations().examined == 2
    assert capfd.readouterr() == ("", "")


def test_a_rule_about_nothing_fails(docs_folder: pathlib.Path) -> None:
    c = corpus(roots=["docs/b.md"])
    for each in (links(c).should().resolve(), links(c).should().resolve().excluding(pattern(".")), docs(c).that().satisfy(are_frozen()).should().have_title()):
        with pytest.raises(ArchRuleError, match="examined"):
            each.check()
    links(c).should().resolve().expect_empty().check()


def test_an_exclusion_is_the_judges_and_the_reports(docs_folder: pathlib.Path) -> None:
    write(docs_folder, {"docs/b.md": "# B\n\n[d](d.md)\n"})
    rule = links(corpus(roots=["docs/**"])).should().resolve().rule(id="docs/links")
    for one in (pattern(r"C\.MD", "i"), "docs/a.md → c.md"):
        (left,) = rule.excluding(one).violations()
        assert (left.file, left.line) == (str(docs_folder / "docs/b.md"), 3)
    for judge in (rule.excluding(pattern(".")).check, rule.excluding(pattern("c.md"), pattern("d.md")).check):
        with pytest.raises(ArchRuleError, match="suppressed every one of them"):
            judge()
    # One that matches no finding is a finding of the rule (ADR-028 clause 6), but where `silent()` says why it may (bug 0918).
    with pytest.raises(ArchRuleError, match=r"(?s)\[3 of 3\].*This exclusion excludes nothing: \"gone\.md\" matches no finding of 'docs/links'"):
        rule.excluding("gone.md").check()
    assert [one.element for one in rule.excluding("gone.md").violations()][2:] == ['"gone.md"']
    assert len(rule.excluding(silent("gone.md", "only one of the corpora has it")).violations()) == 2


def test_a_rule_the_judge_refuses_is_never_reported_as_judged(docs_folder: pathlib.Path) -> None:
    rule = links(corpus(roots=["docs/**"])).should().resolve().excluding("c.md").rule(id="docs/links", imperative="Mend the link")
    for judge in (rule.check, rule.warn, rule.violations):
        with pytest.raises(Refused, match="`imperative`") as refused:
            judge()
        assert refused.value.subject == "docs/links"
    # A later `rule()` without an id takes the first one's away, from the refusal as from the findings.
    with pytest.raises(Refused, match="`imperative`") as refused:
        rule.rule(because="a reader follows them", imperative="Mend the link").check()
    assert refused.value.subject == "(no id)"


def test_a_rule_with_no_id_is_named_by_its_sentence(docs_folder: pathlib.Path) -> None:
    c = corpus(roots=["docs/**"])
    with pytest.raises(ArchRuleError) as failed:
        links(c).that().are_internal().should().resolve().check()
    assert failed.value.violations[0].rule == "that are internal should resolve to an existing file"
    with pytest.raises(Refused) as refused:
        links(c).that().are_internal().should().resolve().rule(because="a reader follows them", imperative="Mend it").check()
    assert refused.value.subject == "(no id)", "the engine gives no sentence of a chain it does not take"


# ---- a preset -----------------------------------------------------------------------------------------------------------------------

#: A decision record whose table cites a file that is not there and has a tier that is none, and one with no table.
DECIDED = {
    "adr/001.md": "# 1\n\n## Enforcement\n\n| Clause | Tier | Mechanism | Status |\n| --- | --- | --- | --- |\n| **1** | 9 | `src/gone.ts` | gated |\n",
    "adr/002.md": "# 2\n\nNo table.\n",
}
LANE = {"lane/completed/1.md": "# 1\n\n**State:** Done\n\n- [ ] open\n", "lane/2.md": "# 2\n\n**State:** Draft\n\n- [ ] open\n"}


@pytest.fixture
def decided(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> Corpus:
    write(tmp_path, DECIDED | LANE)
    monkeypatch.chdir(tmp_path)
    return corpus(roots=["**/*.md"])


def test_a_preset_that_fails_raises_what_it_found(decided: Corpus) -> None:
    with pytest.raises(ArchRuleError, match="cites missing file") as failed:
        adr_enforcement(decided, dir="adr/**", reason="it is decided")
    assert [(one.rule_id, pathlib.Path(one.file or "").name) for one in failed.value.violations] == [
        ("adr/enforcement-declared", "002.md"), ("adr/valid-tiers", "001.md"), ("adr/citations-resolve", "001.md")]
    assert failed.value.reason == "it is decided" and "it is decided" in str(failed.value)
    with pytest.raises(ArchRuleError, match="ledger/silent-open-box") as failed:
        honesty_at_close(decided, done_folders=["completed"])
    assert [one.line for one in failed.value.violations] == [5]


def test_a_preset_hands_back_or_warns_what_it_found(decided: Corpus, recwarn: pytest.WarningsRecorder) -> None:
    found = adr_enforcement(decided, dir="adr/**", report="return")
    assert (len(found), found.examined) == (3, 6) and not recwarn.list
    assert adr_enforcement(decided, dir="adr/**", report="warn") == found
    (told,) = recwarn.list
    assert told.category is ArchWarning and "[3 of 3]" in str(told.message) and told.filename == __file__


def test_a_preset_over_nothing_fails_and_warns_of_nothing_instead(decided: Corpus) -> None:
    for report in ("raise", "warn"):
        with pytest.raises(ArchRuleError, match="examined zero units"):
            adr_enforcement(decided, dir="no-such/**", report=report)
    found = adr_enforcement(decided, dir="no-such/**", report="return")
    assert found and found.examined == 0
    lane = corpus_from_text({"lane/README.md": "# The board\n"})
    with pytest.raises(ArchRuleError, match="examined zero units"):
        honesty_at_close(lane, board_files=["README.md"])
    assert honesty_at_close(lane, board_files=["README.md"], expect_empty_headers=True) == []


def test_a_preset_takes_its_options(decided: Corpus) -> None:
    third = corpus_from_text({"adr/001.md": DECIDED["adr/001.md"].replace("| 9 |", "| 3 |")})
    held = adr_enforcement(third, dir="adr/**", tiers=[3], verify_citations=False)
    assert held == [] and held.examined == 2
    with pytest.raises(ArchRuleError, match="no valid tier"):
        adr_enforcement(third, dir="adr/**", tiers=[1, 2], verify_citations=False)
    with pytest.warns(ArchWarning, match="adr/valid-tiers"):
        left = adr_enforcement(decided, dir="adr/001.md", overrides={"adr/valid-tiers": "warn", "adr/citations-resolve": "off"})
    assert [one.rule_id for one in left] == []


def test_a_preset_refuses_what_it_does_not_take_in_pythons_words(decided: Corpus) -> None:
    with pytest.raises(ArchConfigError, match="^honesty_at_close was given `states` without `terminal_states`") as refused:
        honesty_at_close(decided, states=["Draft"], report="return")
    assert (refused.value.reason, refused.value.subject) == ("rule-misconfigured", "honesty_at_close")


def test_a_preset_reads_a_waiver_where_its_corpus_is(tmp_path: pathlib.Path) -> None:
    waiver = "<!-- eess-exclude-start adr/valid-tiers: later -->\n\n"
    waived = DECIDED["adr/001.md"].replace("## Enf", f"{waiver}## Enf") + "\n<!-- eess-exclude-end -->\n"
    root = tmp_path / "claimed"
    for text, ids in ((DECIDED["adr/001.md"], ["adr/valid-tiers"]), (waived, [])):
        found = adr_enforcement(corpus_from_text({"adr/001.md": text}), dir="adr/**", verify_citations=False, report="return")
        assert [one.rule_id for one in found] == ids
    # A file on disk at the path of a text waives nothing of it.
    c = corpus_from_text({"adr/001.md": DECIDED["adr/001.md"]}, root=str(root))
    write(root, {"adr/001.md": waived})
    assert len(adr_enforcement(c, dir="adr/**", verify_citations=False, report="return")) == 1


def test_a_preset_that_fails_as_a_rule_file_is_loaded_fails_the_run(decided: Corpus, tmp_path: pathlib.Path) -> None:
    write(tmp_path, {"adr/001.md": DECIDED["adr/001.md"].replace("| 9 |", "| 3 |"), "rules.py": """
        from eess_md import corpus, docs
        from eess_md.rules.adr import adr_enforcement

        c = corpus(roots=["adr/**"])
        adr_enforcement(c, dir="adr/**", overrides={"adr/enforcement-declared": "off", "adr/citations-resolve": "off"})
        RULES = [docs(c).should().have_title().rule(id="adr/titles")]
        """})
    assert eess(tmp_path, "check", "--format", "terminal", "rules.py").returncode == 0
    write(tmp_path, {"adr/001.md": DECIDED["adr/001.md"]})
    ran = eess(tmp_path, "check", "--format", "terminal", "rules.py")
    assert ran.returncode == 1 and 'no valid tier' in ran.stderr, ran.stdout + ran.stderr


@pytest.mark.parametrize(("judged", "found"), [
    pytest.param("adr_enforcement(corpus(roots=['adr/**']), dir='adr/**')",
                 [("adr/enforcement-declared", "adr/002.md", 1), ("adr/valid-tiers", "adr/001.md", 5), ("adr/citations-resolve", "adr/001.md", 5)],
                 id="a preset"),
    pytest.param("links(corpus(roots=['docs/**'])).should().resolve().rule(id='docs/links').check()",
                 [("docs/links", "docs/a.md", 4), ("docs/links", "docs/a.md", 5)], id="a check"),
    pytest.param("adr_enforcement(corpus(roots=['adr/**']), dir='nowhere/**', overrides={'adr/enforcement-declared': 'off', 'adr/citations-resolve': 'off'})",
                 [("adr/valid-tiers", "rules.py", 1)], id="a preset over nothing"),
])
def test_what_is_found_as_a_rule_file_is_loaded_is_said_at_its_own_place(tmp_path: pathlib.Path, judged: str, found: list[tuple[str, str, int]]) -> None:
    """`found` is what `eess-ts check --format json` answers for the same rule files written in TypeScript (`adrEnforcement(…)` and
    `….check()` at the top of a file), over these documents: each finding, then one of the rule file, which stopped there, by the line
    of the call here (plan 0686, task 42) and by the file's first there. A finding that has no place is given the rule file's here, as
    both languages give it to a rule's of `RULES`; there it has none."""
    write(tmp_path, DECIDED | {"docs/a.md": "# A\n\n[b](b.md)\n[c](c.md)\n[d](d.md)\n", "docs/b.md": "# B\n", "rules.py": f"""
        from eess_md import corpus, docs, links
        from eess_md.rules.adr import adr_enforcement

        {judged}
        RULES = [docs(corpus(roots=["docs/**"])).should().have_title().rule(id="docs/titles")]
        """})
    ran = eess(tmp_path, "check", "--format", "json", "rules.py")
    said = json.loads(ran.stdout)
    places = [(v["ruleId"] or v["rule"], str(pathlib.Path(v["file"]).relative_to(tmp_path)) if v["file"].startswith("/") else v["file"], v["line"])
              for v in said["violations"]]
    assert (ran.returncode, places) == (1, [*found, ("eess: rule file", "rules.py", 5)])
    assert said["summary"]["errors"] == len(found) + 1
    terminal = eess(tmp_path, "check", "--format", "terminal", "rules.py")
    assert terminal.returncode == 1 and "a fault of the rule file" not in terminal.stderr, terminal.stderr
    at = [terminal.stderr.index(f"{file}:{line}") for _, file, line in found]
    assert max(at) < terminal.stderr.index("This rule file stopped at what is found above"), terminal.stderr


# ---- a corpus -----------------------------------------------------------------------------------------------------------------------


def test_a_corpus_is_what_it_was_when_it_was_made(docs_folder: pathlib.Path) -> None:
    c = corpus(roots=["docs/**"])
    (docs_folder / "docs/a.md").write_text("# A\n\n[b](b.md)\n", encoding="utf-8")
    with pytest.raises(ArchRuleError):
        links(c).should().resolve().check()
    links(corpus(roots=["docs/**"])).should().resolve().check()


def test_what_a_rule_reads_beside_its_corpus_is_read_in_the_folder_of_the_corpus(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    write(tmp_path, {"short/docs/a.md": "# A\n\n`src/a.py:9`\n", "short/docs/src/a.py": "one\n", "long/docs/a.md": "# A\n", "long/docs/src/a.py": "line\n" * 20})
    monkeypatch.chdir(tmp_path / "short")
    rule = pointers(corpus(roots=["*.md"], cwd="docs")).should().resolve()
    monkeypatch.chdir(tmp_path / "long")
    with pytest.raises(ArchRuleError, match="stale code pointer"):
        rule.check()


def test_a_folder_the_engine_does_not_walk_is_none_a_link_resolves_to(docs_folder: pathlib.Path) -> None:
    write(docs_folder, {"docs/a.md": "# A\n\n[built](../dist/b.md)\n", "dist/b.md": "# B\n"})
    with pytest.raises(ArchRuleError, match="dist/b.md"):
        links(corpus(roots=["docs/**"])).should().resolve().check()


def test_a_corpus_is_read_from_the_folder_it_is_given(docs_folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    here = corpus(roots=["**/*.md"], cwd="docs")
    monkeypatch.chdir("/")
    (one,) = links(here).should().resolve().violations()
    assert one.file == os.path.relpath(docs_folder / "docs/a.md", "/")
    with pytest.raises(ArchConfigError, match="names no folder") as refused:
        corpus(roots=["**"], cwd="")
    assert refused.value.subject == "corpus"


#: What TypeScript names `docs/a.md` by for each way to write `cwd`, where the process stands in the folder above: what
#: `corpus({ roots: ['**/a.md'], cwd })` gives in Node, which keeps a leading `./`.
@pytest.mark.parametrize(("cwd", "file"), [
    ("docs", "docs/a.md"), ("docs/", "docs/a.md"), ("./docs", "./docs/a.md"), (".", "./docs/a.md"), ("../{here}/docs", "../{here}/docs/a.md"),
    (None, "{whole}/docs/a.md"), ("{whole}/docs", "{whole}/docs/a.md"),
])
def test_a_file_is_named_as_typescript_names_it(cwd: str | None, file: str, docs_folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    placed = {"here": docs_folder.name, "whole": str(docs_folder)}
    named: Any = {} if cwd is None else {"cwd": cwd.format(**placed)}
    file = file.format(**placed)
    rule = links(corpus(roots=["**/a.md"], **named)).should().resolve().rule(id="docs/links")
    assert [one.file for one in rule.violations()] == [file]
    for end in (rule.excluding(file).check, rule.excluding(file).warn):
        with pytest.raises(ArchRuleError, match="suppressed every one of them"):
            end()
    # Written from where the process stands by then, as a set of eess-gherkin's is in both languages.
    write(docs_folder, {"elsewhere/docs/a.md": "# A\n"})
    monkeypatch.chdir(docs_folder / "elsewhere")
    assert [one.file for one in rule.violations()] == [file if file.startswith("/") else "../docs/a.md"]


@pytest.mark.parametrize(("known", "judged", "file"), [
    ({"cwd": "."}, {}, "{whole}/docs/b.md"), ({"cwd": "docs"}, {}, "{whole}/docs/b.md"), ({}, {"cwd": "."}, "./docs/b.md"),
    ({"cwd": "docs"}, {"cwd": "."}, "./docs/b.md"), ({"cwd": "."}, {"cwd": "docs"}, "docs/b.md"), ({}, {}, "{whole}/docs/b.md"),
])
def test_a_file_is_named_by_its_own_corpus_and_not_by_one_whose_words_a_rule_reads(
        known: Any, judged: Any, file: str, docs_folder: pathlib.Path) -> None:
    """Each `file` as TypeScript says it. Named by the other corpus, an exclusion matches here that matches nothing in TypeScript."""
    write(docs_folder, {"docs/words.md": "# Words\n\n## Open\n", "docs/b.md": "# B\n\n**Status:** Nope\n"})
    words = vocabulary(corpus(roots=["**/words.md"], **known), from_headings={"files": "**/words.md", "depth": 2})
    rule = fields(corpus(roots=["**/b.md"], **judged), label="Status", forms=["bold"]).should().resolve_against(words)
    file = file.format(whole=docs_folder)
    assert [one.file for one in rule.violations()] == [file]
    rule.excluding(file).expect_all_excluded().check()
    for other in {"docs/b.md", "./docs/b.md", f"{docs_folder}/docs/b.md"} - {file}:
        with pytest.raises(ArchRuleError, match=f"(?s)'Nope'.*This exclusion excludes nothing: \"{re.escape(other)}\""):
            rule.excluding(other).expect_all_excluded().check()


def test_a_corpus_in_the_folder_above_names_its_files_from_there(docs_folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    write(docs_folder, {"tests/a.md": "# A\n\n[c](c.md)\n"})
    monkeypatch.chdir(docs_folder / "tests")
    found = links(corpus(roots=["**/a.md"], cwd="..")).should().resolve().violations()
    assert [one.file for one in found] == ["../docs/a.md", "../tests/a.md"]


def test_a_preset_names_its_files_alike(docs_folder: pathlib.Path) -> None:
    write(docs_folder, {"plans/completed/1.md": "# 1\n\nState: Done\n\n- [ ] one\n"})
    (one,) = honesty_at_close(corpus(roots=["**"], cwd="plans"), report="return")
    assert one.file == "plans/completed/1.md"
    with pytest.raises(ArchRuleError, match=r"\n  plans/completed/1\.md:5 — "):
        honesty_at_close(corpus(roots=["**"], cwd="plans"))


def test_a_waiver_is_read_in_the_folder_a_rule_is_judged_from(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """Another thread may move the process while a rule is judged: a file of the same name there waives nothing here."""
    bare, waived = "# A\n\n\n[c](c.md)\n", "# A\n\n<!-- eess-exclude docs/links: written later -->\n[c](c.md)\n"
    write(tmp_path, {"bare/docs/a.md": bare, "waived/docs/a.md": waived})
    monkeypatch.chdir(tmp_path / "bare")
    rule = links(corpus(roots=["*.md"], cwd="docs")).should().resolve().rule(id="docs/links")
    monkeypatch.chdir(tmp_path / "waived")
    links(corpus(roots=["*.md"], cwd="docs")).should().resolve().rule(id="docs/links").check()
    with pytest.raises(ArchRuleError, match=r"\.\./bare/docs/a\.md:4"):
        rule.check()
    monkeypatch.chdir(tmp_path / "bare")
    reported = every_dialects.reported

    def moved(*args: Any, **members: Any) -> dict[str, Any]:
        monkeypatch.chdir(tmp_path / "waived")
        return reported(*args, **members)

    monkeypatch.setattr("eess._runtime.reported", moved)
    with pytest.raises(ArchRuleError, match="broken link"):
        rule.check()


LEFT_OVER = "# A\n\n<!-- eess-exclude docs/links: the page was missing once -->\n[b](b.md)\n"
IN_USE = "# C\n\n<!-- eess-exclude docs/links: written later -->\n[c](gone.md)\n"
B = {"docs/b.md": "# B\n"}


@pytest.mark.parametrize("texts", [False, True], ids=["on disk", "of texts"])
def test_a_waiver_that_waives_nothing_is_an_error_in_every_document_of_the_corpus(
        texts: bool, tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """ADR-028: the engine that judged the rule names the documents that hold a waiver of it, and the kernel's terminal, which
    has the receipt and no corpus, reads them: where the rule has no finding, does not select the document, or both."""
    monkeypatch.chdir(tmp_path)

    def judged(files: dict[str, str], roots: str = "docs/**") -> tuple[Any, list[str]]:
        """The rule over `files`, and `<document>:<line>` of each waiver it says waives nothing."""
        folder = tmp_path / str(len([*tmp_path.iterdir()]))
        write(folder, files)
        c = corpus_from_text(files) if texts else corpus(roots=["**"], cwd=folder.name)
        selected: Any = define_predicate(f"under {roots}", lambda link: link.doc.rel_path.startswith(roots[:-2]))
        rule = links(c).that().satisfy(selected).should().resolve().rule(id="docs/links")
        stale = [one for one in rule.violations() if "waives nothing" in one.message]
        return rule, [f"{one.file[one.file.index(top):]}:{one.line}" for one in stale for top in ("docs/", "other/") if top in one.file]

    rule, stale = judged({"docs/a.md": LEFT_OVER, **B})
    assert stale == ["docs/a.md:3"]
    for ended in (rule.check, rule.warn):
        with pytest.raises(ArchRuleError, match=r"(?s)waives nothing.*docs/a\.md:3"):
            ended()
    # In a document the rule does not select, and beside one in use, which is no finding: said to a run, which `violations()` is
    # for. A rule ended alone speaks of the documents that hold what it examined (clause 7), and there is none.
    rule, stale = judged({"docs/c.md": IN_USE, **B, "other/a.md": LEFT_OVER.replace("b.md", "../docs/b.md")})
    assert stale == ["other/a.md:3"]
    rule.check()
    rule.warn()
    # A rule that did not judge says nothing of it.
    assert judged({"docs/a.md": LEFT_OVER, **B}, roots="dcos/**")[1] == []


def test_a_presets_rule_says_it_of_a_record_with_no_finding(tmp_path: pathlib.Path) -> None:
    text = DECIDED["adr/001.md"].replace("| 9 |", "| 3 |").replace("## Enf", "<!-- eess-exclude adr/valid-tiers: undecided once -->\n\n## Enf")
    write(tmp_path, {"adr/001.md": text})
    for c in (corpus_from_text({"adr/001.md": text}), corpus(roots=["**"], cwd=str(tmp_path))):
        (one,) = adr_enforcement(c, dir="adr/**", verify_citations=False, report="return")
        assert (one.rule_id, "waives nothing" in one.message) == ("adr/valid-tiers", True), one


STATE: Any = {"label": "State", "forms": ["plain"]}


async def later(*_: object) -> bool:
    return True


#: What a rule computed from an empty list, or from a function that is not one of a rule's, comes to: each once a pass.
SAYS_NOTHING: list[tuple[Callable[[Corpus], Rule], type[Exception], str]] = [
    (lambda c: docs(corpus(roots=[])).should().have_title(), ArchRuleError, "loaded zero units"),
    (lambda c: docs(c).should().have_table(columns=[]), TypeError, "`columns` is empty"),
    (lambda c: rows(c, columns={}).should().satisfy(define_condition("hold", lambda found, context: [])), TypeError, "`columns` is empty"),
    (lambda c: docs(c).should().agree_with_folder(field=STATE, groups=[], direction="both"), ArchConfigError, "group"),
    (lambda c: docs(c).should().agree_with_folder(
        field=STATE, groups=[{"values": ["Done"], "folders": "rest"}, {"values": ["Open"], "folders": "rest"}], direction="both"), ArchConfigError, "rest"),
    # A function of the author's own that answers nothing a rule can take (plan 0686, tasks 117 and 85): refused by name.
    (lambda c: docs(c).that().satisfy(define_predicate("are late", later)).should().have_title(), ArchConfigError, "a coroutine.*so the rule judged nothing"),  # type: ignore[arg-type]
    (lambda c: docs(c).should().satisfy(define_condition("answer a text", lambda found, context: "none")), ArchConfigError, "answered 'none'.*so the rule judged nothing"),  # type: ignore[arg-type,return-value]
    (lambda c: code_blocks(parse_code_blocks(c, language="mermaid", parser={
        "name": "p", "version": "1", "canaries": [], "parse": lambda texts, options: []})).should().parse(), ArchConfigError, "parse_code_blocks"),
]


@pytest.mark.parametrize(("write", "raises", "says"), SAYS_NOTHING)
def test_a_rule_that_says_nothing_is_no_pass(
    docs_folder: pathlib.Path, write: Callable[[Corpus], Rule], raises: type[Exception], says: str) -> None:
    with pytest.raises(raises, match=says):
        write(corpus(roots=["docs/**"])).check()


def test_no_document_is_sent_while_a_rule_is_written(monkeypatch: pytest.MonkeyPatch) -> None:
    # One that is costs its size at each step that the engine is asked of: 20 rules over 2.5 MB took 5 s to write.
    c = corpus_from_text({"docs/a.md": "# A\n\nThe marked text.\n\nState: Done\n"})
    sent, judge = list[str](), eess_binding.Engine.judge

    def asks(self: eess_binding.Engine, request: str) -> str:
        sent.append(request)
        return judge(self, request)

    monkeypatch.setattr(eess_binding.Engine, "judge", asks)
    first = mentions(c, pattern=pattern("bug 1")).that().satisfy(in_documents(predicate_have_section("A"))).should().be_linked()
    second = docs(c).that().have_field(label="State", forms=["plain"]).should().have_section("A").and_should().have_title()
    # Asked where TypeScript's builder is: of `mentions`, `predicate_have_section` and `be_linked`, then of `have_field` and `have_section`.
    assert [json.loads(each)["plan"]["chain"][-1]["name"] for each in sent] == [
        "mentions", "predicateHaveSection", "beLinked", "haveField", "haveSection"]
    assert not [each for each in sent if "marked" in each]
    # Judged, one is sent only where something is found in it, for the comment there that may waive it.
    assert (first.violations().examined, second.violations().examined, len(second.violations())) == (0, 1, 0)
    assert not [each for each in sent if "marked" in each]


def test_a_check_of_a_step_that_was_not_made_is_no_step_taken(monkeypatch: pytest.MonkeyPatch) -> None:
    rule = docs(corpus_from_text({"a.md": "# A\n"})).should()
    monkeypatch.setattr(_runtime, "asked", lambda ask, request, subject: {} if request["op"] == "judge" else asked(ask, request, subject))
    with pytest.raises(EngineFault, match="validate"):
        rule.have_section("A")


def test_what_is_no_corpus_is_refused_where_it_is_written(docs_folder: pathlib.Path) -> None:
    with pytest.raises(ArchConfigError, match="'dcos/\\*\\*' matches no file") as refused:
        corpus(roots=["docs/**", "dcos/**"])
    assert (refused.value.subject, refused.value.reason) == ("corpus", "corpus-not-taken")
    with pytest.raises(ArchConfigError) as refused:
        corpus_from_text({"./a.md": "# A"})
    assert refused.value.subject == "corpus_from_text"
    with pytest.raises(ArchConfigError, match="leave `root` unset"):
        corpus_from_text({"a.md": "# A"}, root=str(docs_folder))
    # External roots are the disk's, which a corpus of texts is not: said of the step, and not when the rule is judged.
    text = corpus_from_text({"a.md": "# A\n\n`src/a.py:1`\n"})
    with pytest.raises(ArchConfigError) as refused:
        pointers(text).should().resolve(external_roots=["../other"])
    assert refused.value.subject == "resolve"


def test_a_root_the_texts_name_themselves_has_no_other_to_write(monkeypatch: pytest.MonkeyPatch) -> None:
    def refuses(root: str, texts: object) -> None:
        raise ArchConfigError(f"{root} is on disk", reason="texts-not-registered", subject=root)

    monkeypatch.setattr(_runtime, "register_source_text", refuses)
    made: list[tuple[Callable[[], object], bool]] = [
        (lambda: corpus_from_text({"a.md": "# A\n"}), False), (lambda: corpus_from_text({"a.md": "# A\n"}, root="/mine"), True)]
    for make, remedy in made:
        with pytest.raises(ArchConfigError, match="is on disk") as refused:
            make()
        assert ("leave `root` unset" in str(refused.value)) is remedy, refused.value


def test_a_text_is_waived_by_itself_and_never_by_a_file_at_its_path(tmp_path: pathlib.Path) -> None:
    waiver = "<!-- eess-exclude t/links: it is meant -->\n"
    root = tmp_path / "claimed"
    c = corpus_from_text({"a.md": "# A\n\n\n[c](c.md)\n"}, root=str(root))
    write(root, {"a.md": f"# A\n\n{waiver}[c](c.md)\n"})
    with pytest.raises(ArchRuleError):
        links(c).should().resolve().rule(id="t/links").check()
    waived = corpus_from_text({"a.md": f"# A\n\n{waiver}[c](c.md)\n"})
    links(waived).should().resolve().rule(id="t/links").check()


def test_a_rule_of_two_corpora_is_judged_on_both() -> None:
    known = corpus_from_text({"words.md": "# Words\n\n## open\n"})
    used = corpus_from_text({"a.md": "# A\n\nState: open\n\nState: shut\n"})
    allowed = vocabulary(known, from_headings={"files": "words.md", "depth": 2})
    found = terms(used, label=pattern("State:")).should().resolve_against(allowed).violations()
    assert ["shut" in one.message for one in found] == [True], found


# ---- the corpus a rule is judged on is its own ------------------------------------------------------------------------------------


def test_each_rule_is_judged_on_its_own_corpus_whatever_handle_answers() -> None:
    # A request made while another is inside its author's function is answered by another handle. No rule of Python's holds a
    # function yet (task 84), so the outer one is asked of the engine itself.
    broken, whole = (corpus_from_text({"a.md": f"# A\n\n[x]({to}.md)\n"}) for to in ("gone", "a"))
    engine = _runtime.HOOK.engine
    named = {"c0": {"ticket": whole._ticket, "key": whole._key}}
    chain = [{"name": "links", "args": [{"corpus": "c0"}]}, {"name": "that", "args": []},
             {"name": "satisfy", "args": [{"host": 0, "as": "predicate", "description": "are looked at"}]}, {"name": "should", "args": []},
             {"name": "resolve", "args": []}]
    outer = {"version": "eess-plan/1", "dialect": "eess-md", "op": "judge", "kind": "rule", "cwd": "/", "context": True, "corpora": named,
             "plan": {"chain": chain}}
    inner: list[Any] = []

    def judge_the_others() -> None:
        inner.append([len(links(c).should().resolve().violations()) for c in (broken, whole, broken)])

    def host(text: str) -> str:
        judge_the_others()
        another = threading.Thread(target=judge_the_others)
        another.start()
        another.join()
        return json.dumps({"values": [True for _ in json.loads(text)["elements"]]})

    said = json.loads(json.loads(engine.judge_with(json.dumps(outer), host))["stdout"])
    assert inner[:2] == [[1, 0, 1], [1, 0, 1]], inner
    assert said["receipt"]["violations"] == [] and said["receipt"]["evidence"]["examined"] == 1, said


OF_ANOTHER = """
    import json
    from eess_md import _runtime, corpus_from_text, links

    mine = corpus_from_text({"a.md": "# A\\n\\n[a](a.md)\\n"})


    def asked(request):
        assert request["corpora"]["c0"]["ticket"] == mine._ticket, "both count from 0"
        return json.loads(_runtime.HOOK.engine.judge(json.dumps(request)))
"""


def test_a_ticket_of_another_process_is_refused_by_name(tmp_path: pathlib.Path) -> None:
    # A rule cannot be sent to another process; its request, which is plain data, can be.
    write(tmp_path, {"other.py": OF_ANOTHER, "parent.py": """
        import concurrent.futures, json, multiprocessing
        import other

        if __name__ == "__main__":
            from eess_md import corpus_from_text, links
            del other.mine
            broken = corpus_from_text({"a.md": "# A\\n\\n[x](gone.md)\\n"})
            request = links(broken).should().resolve().request()
            request["corpora"]["c0"]["ticket"] = 0  # as a parent that made no other corpus first has it
            with concurrent.futures.ProcessPoolExecutor(1, multiprocessing.get_context("spawn")) as pool:
                print(json.dumps(pool.submit(other.asked, request).result()))
    """})
    ran = subprocess.run([sys.executable, "parent.py"], cwd=tmp_path, capture_output=True, text=True, timeout=120)
    assert ran.returncode == 0, ran.stderr
    assert json.loads(ran.stdout)["declined"] == "corpus-of-another-process", ran.stdout


@pytest.mark.skipif(not hasattr(os, "fork"), reason="this system has no fork")
def test_a_forked_process_that_is_refused_is_told_of_the_rule_it_asked(tmp_path: pathlib.Path) -> None:
    # The corpus that nothing held any more was given back first, and the refusal was of that.
    write(tmp_path, {"parent.py": """
        import json, os
        from eess import Refused
        from eess_md import corpus_from_text, docs

        wide = corpus_from_text({f"{at}.md": "# A\\n" for at in range(200)})  # judged on eess's threads, which no fork copies
        rule = docs(wide).should().have_title().rule(id="docs/titles")
        rule.check()
        for _ in range(2):
            corpus_from_text({"gone.md": "# A\\n"})
        reads, writes = os.pipe()
        if not os.fork():
            said = []
            for _ in range(2):
                try:
                    said.append(["judged", rule.violations().examined])
                except Refused as refused:
                    said.append([refused.reason, refused.subject])
            os.write(writes, json.dumps(said).encode())
            os._exit(0)
        os.wait()
        print(os.read(reads, 4096).decode())
    """})
    ran = subprocess.run([sys.executable, "parent.py"], cwd=tmp_path, capture_output=True, text=True, timeout=120)
    assert ran.returncode == 0, ran.stderr
    assert json.loads(ran.stdout) == [["forked-process", "docs/titles"]] * 2, ran.stdout


def test_a_corpus_is_not_pickled_and_says_where_to_load_it() -> None:
    c = corpus_from_text({"a.md": "# A\n"})
    for held in (c, docs(c).should().have_title()):
        for send in (pickle.dumps, copy.deepcopy):
            with pytest.raises(TypeError, match="make it in the process that judges"):
                send(held)


def test_a_corpus_that_is_gone_is_given_back(tmp_path: pathlib.Path) -> None:
    gc.collect()

    def held() -> int:
        """How many tickets the engine holds, which it says of a load: of this one too, which is given back by nothing."""
        load = _runtime._request("load", root=None, texts={"a.md": "# held\n"}, options={})
        tickets: int = asked(_runtime.HOOK.engine.judge, load, "held")["held"]["tickets"]
        return tickets

    before = held()
    for at in range(1000):
        docs(corpus_from_text({"a.md": f"# {at}\n"})).should().have_title().check()
    with pytest.raises(ArchConfigError, match="on disk"):
        corpus_from_text({"a.md": "# A\n"}, root=str(tmp_path))
    gc.collect()
    assert held() == before + 1, "but for the one that asked before"
    # What was given back is refused where a request names it still.
    c = corpus_from_text({"a.md": "# A\n"})
    request = docs(c).should().have_title().request()
    del c
    gc.collect()
    answer = json.loads(_runtime.HOOK.engine.judge(json.dumps(request)))
    assert answer["declined"] == "corpus-released", answer


# ---- a run of `eess check` --------------------------------------------------------------------------------------------------------


def eess(folder: pathlib.Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-m", "eess", *args], cwd=folder, capture_output=True, text=True,
                          env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1"})


def test_eess_check_judges_the_rules_of_a_file(docs_folder: pathlib.Path) -> None:
    write(docs_folder, {"rules.py": """
        from eess_md import corpus, docs, links

        c = corpus(roots=["docs/**"])
        RULES = [docs(c).should().have_title(), links(c).should().resolve().rule(id="docs/links")]
    """})
    ran = eess(docs_folder, "check", "--format", "terminal", "rules.py")
    assert ran.returncode == 1 and "2 rules across 1 file" in ran.stderr and "docs/a.md:4" in ran.stdout + ran.stderr, ran.stdout + ran.stderr
    (docs_folder / "docs/c.md").write_text("# C\n", encoding="utf-8")
    ran = eess(docs_folder, "check", "--format", "terminal", "rules.py")
    assert ran.returncode == 0 and "✓ eess — 2 rules across 1 file · 0 failing" in ran.stderr, ran.stdout + ran.stderr


def test_the_run_counts_what_comments_waived_in_every_dialect(docs_folder: pathlib.Path) -> None:
    pytest.importorskip("eess_py")
    write(docs_folder, {
        "docs/a.md": "# A\n\n<!-- eess-exclude docs/links: it is meant -->\n[c](c.md)\n",
        "app/b.py": "# eess-exclude app/no-json: it is meant\nimport json\n",
        "rules.py": """
            from eess_md import corpus, links
            from eess_py import modules, project, stdlib

            RULES = [
                links(corpus(roots=["docs/**"])).should().resolve().rule(id="docs/links"),
                modules(project()).that().reside_in("app/**").should().not_import(stdlib()).rule(id="app/no-json"),
            ]
        """})
    ran = eess(docs_folder, "check", "--format", "terminal", "rules.py")
    assert ran.returncode == 0 and "2 findings suppressed by inline" in ran.stderr, ran.stdout + ran.stderr
    assert ran.stderr.count("docs/links in ") == ran.stderr.count("app/no-json in ") == 1, ran.stderr


def test_rule_files_of_several_dialects_are_one_run_and_one_report(docs_folder: pathlib.Path) -> None:
    # Plan 0686, task 88: `eess check` takes rule files of every dialect, and the kernel's report counts the findings of each once,
    # a function of the author's among the rules (task 85).
    pytest.importorskip("eess_py")
    pytest.importorskip("eess_gherkin")
    write(docs_folder, {
        "docs/a.md": "# A\n\n[c](c.md)\n",
        "app/b.py": "import json\n",
        "specs/a.feature": "Feature: F\n  Scenario: one\n  Scenario: one\n",
        "md_rules.py": """
            from eess_md import MdLink, corpus, define_condition, each, links

            def local(link: MdLink) -> bool:
                return link.doc.rel_path != "docs/a.md"

            c = corpus(roots=["docs/**"])
            RULES = [links(c).should().resolve().rule(id="docs/links"),
                     links(c).should().satisfy(define_condition("be elsewhere", each(local, "is in a.md"))).rule(id="docs/elsewhere")]
        """,
        "py_rules.py": """
            from eess_py import modules, project, stdlib

            RULES = [modules(project()).that().reside_in("app/**").should().not_import(stdlib()).rule(id="app/no-json")]
        """,
        "spec_rules.py": """
            from eess_gherkin import features, scenarios

            RULES = [scenarios(features(roots=["specs/**"])).should().have_unique_titles().rule(id="specs/titles")]
        """})
    files = ("md_rules.py", "py_rules.py", "spec_rules.py")
    ran = eess(docs_folder, "check", "--format", "json", *files)
    said = json.loads(ran.stdout)
    found = sorted((v["ruleId"], pathlib.Path(v["file"]).name, v["line"]) for v in said["violations"])
    assert (ran.returncode, found) == (1, [("app/no-json", "b.py", 1), ("docs/elsewhere", "a.md", 3), ("docs/links", "a.md", 3),
                                           ("specs/titles", "a.feature", 2), ("specs/titles", "a.feature", 3)]), ran.stdout + ran.stderr
    assert said["summary"]["errors"] == 5
    terminal = eess(docs_folder, "check", "--format", "terminal", *files)
    assert terminal.returncode == 1 and "4 of 4 rules failing" in terminal.stderr and "across 3 files" in terminal.stderr, terminal.stderr
    for at in ("docs/a.md:3", "app/b.py:1", "specs/a.feature:2", "is in a.md"):
        assert at in terminal.stdout + terminal.stderr, (at, terminal.stderr)
    # Mended, the same run is green and says how much it judged.
    write(docs_folder, {"docs/a.md": "# A\n", "docs/b.md": "# B\n\n[a](a.md)\n", "app/b.py": "", "specs/a.feature": "Feature: F\n  Scenario: one\n"})
    mended = eess(docs_folder, "check", "--format", "terminal", *files)
    assert mended.returncode == 0 and "4 rules across 3 files · 0 failing" in mended.stderr, mended.stdout + mended.stderr


def test_a_second_run_counts_its_own_waivers_alone(docs_folder: pathlib.Path) -> None:
    # What an author of a tool that runs `eess check` more than once in a process reads (`eess._cli.main`).
    write(docs_folder, {
        "docs/a.md": "# A\n\n<!-- eess-exclude docs/links: it is meant -->\n[c](c.md)\n",
        "rules.py": """
            from eess_md import corpus, links

            RULES = [links(corpus(roots=["docs/**"])).should().resolve().rule(id="docs/links")]
        """,
        "twice.py": """
            import sys
            from eess import _cli

            for _ in range(2):
                assert _cli.main(["check", "--format", "terminal", "rules.py"]) == 0
        """})
    ran = subprocess.run([sys.executable, "twice.py"], cwd=docs_folder, capture_output=True, text=True, env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1"})
    assert ran.returncode == 0 and ran.stderr.count("1 finding suppressed by inline") == 2, ran.stdout + ran.stderr
