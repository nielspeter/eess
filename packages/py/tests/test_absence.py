"""`not_exist()`, the condition that nothing is selected (plan 0686, task 94): "no broad handler here", "no type ignore in
the domain". Each element the filters select is a finding, on every subject; where they select none the rule passes, and
its receipt says that it is declared so (`declaredEmpty`), as the family's rules of absence do (ADR-010). What empties it
otherwise than the code does is no pass: a glob at fault is the kernel's finding of a broken selector, which outranks a
declaration (ADR-018 clause 3), a name that names nothing is the rule's target fault, and a subject no filter can judge is a
cause (ADR-021). Each red through `rule.check()`, and green once it is mended."""

from __future__ import annotations

import json
import os
import pathlib
import subprocess
import sys
import textwrap
from collections.abc import Callable, Mapping

import eess_binding
import pytest

from eess_py import ArchRuleError, ArchWarning, Rule, calls, classes, comments, except_handlers, functions, modules, project, references, variables
from eess_py._runtime import Project


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


Write = Callable[[Mapping[str, str]], Project]


@pytest.fixture
def at(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> Write:
    """Writes a project in a folder of its own, and stands in it."""
    made = 0

    def write(texts: Mapping[str, str]) -> Project:
        nonlocal made
        made += 1
        folder = tmp_path / f"p{made}"
        for name, text in texts.items():
            (folder / name).parent.mkdir(parents=True, exist_ok=True)
            (folder / name).write_text(text, encoding="utf-8")
        monkeypatch.chdir(folder)
        return project()

    return write


BROAD = "def load(path):\n    try:\n        return open(path).read()\n    except Exception:\n        return None\n"
NARROW = BROAD.replace("Exception", "OSError")
IGNORED = "import os\n\nx = os.nowhere  # type: ignore\n"
TYPED = "import os\n\nx = os.sep\n"
CLEAN = {"app/__init__.py": "", "app/domain/__init__.py": "", "app/other.py": BROAD + "y = len('')  # type: ignore\n"}
MODEL = "app/domain/model.py"


def no_broad_handler(p: Project) -> Rule:
    return except_handlers(p).that().reside_in("app/domain/**").catch_broadly().should().not_exist()


def no_type_ignore(p: Project) -> Rule:
    return comments(p).that().reside_in("app/domain/**").are_type_ignores().should().not_exist()


#: The two rules the task is for: what is planted, the line and the words of its one finding, and the module mended.
PLANTED = [
    pytest.param(no_broad_handler, BROAD, 4, "`except Exception` should not exist", NARROW, id="no broad handler here"),
    pytest.param(no_type_ignore, IGNORED, 3, "`# type: ignore` should not exist", TYPED, id="no type ignore in the domain"),
]


@pytest.mark.parametrize(("rule", "planted", "line", "says", "mended"), PLANTED)
def test_what_is_planted_is_a_finding_and_none_is_green(at: Write, rule: Callable[[Project], Rule], planted: str, line: int,
                                                       says: str, mended: str) -> None:
    with pytest.raises(ArchRuleError) as failed:
        rule(at({**CLEAN, MODEL: planted})).check()
    (found,) = failed.value.violations
    assert (os.path.relpath(found.file), found.line, found.message) == (MODEL, line, says), found
    assert found.suggestion == "Remove it, or change it so that the rule's filters no longer select it."
    # None: green, though the same lies outside the domain, and the receipt says that the rule declares its emptiness.
    green = rule(at({**CLEAN, MODEL: mended}))
    green.check()
    receipt = green.violations()
    assert list(receipt) == [] and receipt.examined == 0 and receipt.evidence["declaredEmpty"] is True, receipt.evidence


#: Every subject has it: a rule over one file, and the elements it finds there.
EVERY = "import os\n\nLIMIT = 3\n\n\nasync def fetch(key):\n    try:\n        return os.system(key)  # type: ignore\n    except Exception:\n        return LIMIT\n\n\nclass Held:\n    pass\n"
SUBJECTS: list[tuple[str, Callable[[Project], Rule], list[tuple[int, str]]]] = [
    ("functions", lambda p: functions(p).that().are_async().should().not_exist(), [(6, "`fetch` should not exist")]),
    ("modules", lambda p: modules(p).should().not_exist(), [(1, "`a` should not exist")]),
    ("calls", lambda p: calls(p).that().call("os.system").should().not_exist(), [(8, "`os.system()` should not exist")]),
    ("references", lambda p: references(p).should().not_exist(),
     [(8, "`os.system` should not exist"), (8, "`key` should not exist"), (9, "`Exception` should not exist"), (10, "`LIMIT` should not exist")]),
    ("except_handlers", lambda p: except_handlers(p).that().catch_broadly().should().not_exist(),
     [(9, "`except Exception` should not exist")]),
    ("variables", lambda p: variables(p).that().are_public().should().not_exist(), [(3, "`LIMIT` should not exist")]),
    ("comments", lambda p: comments(p).that().are_type_ignores().should().not_exist(), [(8, "`# type: ignore` should not exist")]),
    ("classes", lambda p: classes(p).should().not_exist(), [(13, "`Held` should not exist")]),
]


@pytest.mark.parametrize(("rule", "finds"), [pytest.param(rule, finds, id=name) for name, rule, finds in SUBJECTS])
def test_every_subject_has_the_condition(at: Write, rule: Callable[[Project], Rule], finds: list[tuple[int, str]]) -> None:
    found = rule(at({"a.py": EVERY})).violations()
    assert [(f.line, f.message) for f in found] == finds and found.examined == len(finds), list(found)


UNSUPPRESSABLE = "No waiver applies to this."
BROKEN = 'This absence rule examined nothing because its selector reside_in("{}") is broken: {}. It has not been enforcing anything. Correct the selector; do not delete the rule.'
#: A glob that selects nothing because it is at fault, what the finding says of it, and the project's `ignore`.
AT_FAULT = [
    pytest.param("app/domain", "it names a folder, and a glob matches files: write 'app/domain/**'", (), id="a folder"),
    pytest.param("app/domain/**", "it matches 2 Python files the project's ignore leaves out", ("app/domain/**",), id="what the project leaves out"),
    pytest.param("/app/domain/**", "a leading `/` can never match a path relative to the project's root: write 'app/domain/**'", (),
                 id="a text that can never match"),
    pytest.param("app.domain", "it is a module's name, and a glob is a path from the project's root: write 'app/domain/**'", (),
                 id="a package's name"),
    pytest.param("app.domain.model", "it is a module's name, and a glob is a path from the project's root: write 'app/domain/model.py'", (),
                 id="a module's name"),
]


@pytest.mark.parametrize(("glob", "why", "ignore"), AT_FAULT)
@pytest.mark.parametrize("declared", ["", "expect_empty", "expect_non_empty"])
def test_a_selector_at_fault_is_no_absence_whatever_the_rule_declares(at: Write, glob: str, why: str, ignore: tuple[str, ...],
                                                                      declared: str) -> None:
    at({**CLEAN, MODEL: BROAD})
    rule = except_handlers(project(ignore=list(ignore))).that().reside_in(glob).catch_broadly().should().not_exist()
    rule = getattr(rule, declared)() if declared else rule
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    (found,) = failed.value.violations
    assert found.message == BROKEN.format(glob, why), found.message
    assert found.suggestion == f"Correct the glob, so that the rule looks through the files it is about. {UNSUPPRESSABLE}"
    # Nothing waives it, and the receipt claims no emptiness declared.
    with pytest.warns(ArchWarning, match="Unused exclusion"):
        receipt = rule.excluding(found.message).violations()
    assert [f.message for f in receipt] == [found.message] and "declaredEmpty" not in receipt.evidence, receipt.evidence
    # Written as the finding says, it finds what was planted.
    with pytest.raises(ArchRuleError) as failed:
        no_broad_handler(project()).check()
    assert [f.message for f in failed.value.violations] == ["`except Exception` should not exist"]


def test_a_glob_written_with_backslashes_is_no_absence(at: Write) -> None:
    """As eess-md says it of a corpus's glob, in the kernel's words: red where the glob written with `/` matches files, and no
    more than a path that is not there where it does not."""
    p = at({**CLEAN, MODEL: BROAD})
    with pytest.raises(ArchRuleError) as failed:
        except_handlers(p).that().reside_in("app\\domain\\**").catch_broadly().should().not_exist().check()
    (found,) = failed.value.violations
    assert found.message.startswith("This absence rule examined nothing because its selector reside_in(")
    assert "is broken: a `\\` is an escape in a glob, not a path separator: write 'app/domain/**'. It has not" in found.message, found.message
    except_handlers(p).that().reside_in("legacy\\old\\**").catch_broadly().should().not_exist().check()


#: A filter whose glob is the very glob that selects: the one named, and what it leaves out.
LEAVE_NONE: list[tuple[str, Callable[[Project], Rule], str, str]] = [
    ("a selecting glob's own text",
     lambda p: except_handlers(p).that().reside_in("*/domain/**").do_not_reside_in("*/domain/**").catch_broadly().should().not_exist(),
     'do_not_reside_in("*/domain/**")', 'it leaves out every file that reside_in("*/domain/**") selects'),
    ("the same text after a leading dot segment",
     lambda p: except_handlers(p).that().reside_in("app/domain/**").do_not_reside_in("./app/domain/**").catch_broadly().should().not_exist(),
     'do_not_reside_in("./app/domain/**")', 'it leaves out every file that reside_in("app/domain/**") selects'),
    ("the same text as a negated selector",
     lambda p: except_handlers(p).that().reside_in("app/domain/**").reside_in("!app/domain/**").catch_broadly().should().not_exist(),
     'reside_in("!app/domain/**")', 'it leaves out every file that reside_in("app/domain/**") selects'),
]
#: Filters that leave nothing in another way, which is not asked (bug 1046): green, as before `not_exist()` had a check of it.
NOT_ASKED: list[tuple[str, Callable[[Project], Rule]]] = [
    ("every file", lambda p: except_handlers(p).that().do_not_reside_in("**").catch_broadly().should().not_exist()),
    ("the folder another selects in",
     lambda p: except_handlers(p).that().reside_in("app/domain/**").do_not_reside_in("app/**").catch_broadly().should().not_exist()),
]


@pytest.mark.parametrize("rule", [pytest.param(rule, id=name) for name, rule in NOT_ASKED])
def test_a_filter_that_leaves_nothing_in_another_way_is_not_seen(at: Write, rule: Callable[[Project], Rule]) -> None:
    rule(at({**CLEAN, MODEL: BROAD})).check()


#: Filters that leave out all but something: such a rule can fail, so it is none at fault. The exclusion, and the one file it leaves.
ALL_BUT = [
    pytest.param("app/**/!(conftest).py", "app/conftest.py", id="all but one file by its name"),
    pytest.param("app/**/[^_]*", "app/_private.py", id="all but names that begin so"),
    pytest.param("app/!(tests)/**", "app/tests/t.py", id="all but one folder"),
    pytest.param("app/{*,*/*}", "app/x/y/deep.py", id="all but what lies deeper"),
]


@pytest.mark.parametrize(("left_out", "kept"), ALL_BUT)
def test_a_filter_that_leaves_out_all_but_something_is_none_at_fault(at: Write, left_out: str, kept: str) -> None:
    """Green with nothing planted where the rule looks, and the finding once something is (the second look at the pull request)."""
    def rule(p: Project) -> Rule:
        return except_handlers(p).that().reside_in("app/**").do_not_reside_in(left_out).catch_broadly().should().not_exist()

    rule(at({**CLEAN, MODEL: BROAD, kept: NARROW})).check()
    with pytest.raises(ArchRuleError) as failed:
        rule(at({**CLEAN, MODEL: BROAD, kept: BROAD})).check()
    assert [(os.path.relpath(f.file), f.message) for f in failed.value.violations] == [(kept, "`except Exception` should not exist")]


def test_a_glob_written_whole_under_a_root_given_whole_is_asked_of_the_rest(at: Write) -> None:
    """A leading `/` is no fault of its text there: the glob is a path under the root, at fault where the rest of it matches files
    and a path that is not there where it does not. No recorded set holds an absolute path, so this holds the engine's half."""
    at({**CLEAN, MODEL: BROAD})
    root = str(pathlib.Path.cwd())
    whole = except_handlers(project(root)).that().reside_in(f"{root}/app/domain/**").catch_broadly().should().not_exist()
    with pytest.raises(ArchRuleError) as failed:
        whole.check()
    (found,) = failed.value.violations
    assert f"is broken: a glob is read from the project's root `{root}`: write 'app/domain/**'. It has not" in found.message, found.message
    except_handlers(project(root)).that().reside_in(f"{root}/app/domian/**").catch_broadly().should().not_exist().check()


def test_a_files_name_that_could_be_a_modules_is_a_file(at: Write) -> None:
    """ "That file stays gone": green though a package `legacy/py/` is there, and red the day the file is."""
    p = at({**CLEAN, "legacy/py/__init__.py": ""})
    modules(p).that().reside_in("legacy.py").should().not_exist().check()
    pathlib.Path("legacy.py").write_text("", encoding="utf-8")
    with pytest.raises(ArchRuleError):
        modules(project()).that().reside_in("legacy.py").should().not_exist().check()


@pytest.mark.parametrize(("rule", "site", "why"), [pytest.param(rule, site, why, id=name) for name, rule, site, why in LEAVE_NONE])
def test_a_filter_that_leaves_out_all_the_rule_selects_is_no_absence(at: Write, rule: Callable[[Project], Rule], site: str, why: str) -> None:
    """Such a rule can never find anything, whatever the code does (ADR-018): red, and red with `expect_empty()` too."""
    p = at({**CLEAN, MODEL: BROAD})
    for declared in (rule(p), rule(p).expect_empty()):
        with pytest.raises(ArchRuleError) as failed:
            declared.check()
        (found,) = failed.value.violations
        assert found.message == f"This absence rule examined nothing because its selector {site} is broken: {why}. It has not been enforcing anything. Correct the selector; do not delete the rule.", found.message
        assert found.suggestion == f"Narrow the filter, or take it out, so that the rule has files to look through. {UNSUPPRESSABLE}"
    # A filter that leaves out a part of it leaves a rule that finds what is planted.
    with pytest.raises(ArchRuleError) as failed:
        except_handlers(p).that().reside_in("app/**").do_not_reside_in("app/other.py").catch_broadly().should().not_exist().check()
    assert [f.message for f in failed.value.violations] == ["`except Exception` should not exist"]


def test_a_folder_that_is_not_there_is_what_a_rule_of_absence_asserts(at: Write) -> None:
    """The ratchet: "the legacy folder stays gone". Green while it is, with the glob that matched nothing in the receipt, and red the
    day a module lies there; with `expect_non_empty()` it is red while it is gone."""
    p = at(CLEAN)
    gone = modules(p).that().reside_in("legacy/**").should().not_exist()
    gone.check()
    receipt = gone.violations()
    assert list(receipt) == [] and receipt.evidence["declaredEmpty"] is True
    assert receipt.evidence["deadGlob"].startswith('reside_in("legacy/**") matches no file')
    # The limit, as the family has it: a segment misspelt reads as a folder that is gone, and passes; `expect_non_empty()` is for
    # a folder that must be there.
    misspelt = modules(p).that().reside_in("app/domian/**").should().not_exist()
    misspelt.check()
    with pytest.raises(ArchRuleError):
        misspelt.expect_non_empty().check()
    with pytest.raises(ArchRuleError) as failed:
        gone.expect_non_empty().check()
    assert "expect_non_empty()" in failed.value.violations[0].message
    pathlib.Path("legacy").mkdir()
    pathlib.Path("legacy/old.py").write_text("", encoding="utf-8")
    with pytest.raises(ArchRuleError) as failed:
        modules(project()).that().reside_in("legacy/**").should().not_exist().check()
    assert [f.message for f in failed.value.violations] == ["`legacy.old` should not exist"]


def test_a_name_that_names_nothing_is_no_absence(at: Write) -> None:
    p = at({"a.py": EVERY})
    for rule, says in [
        (calls(p).that().call("os.sytem").should().not_exist(), 'this rule\'s target call("os.sytem") names nothing: `os` binds no `sytem`'),
        (functions(p).that().have_decorator("functools.cahce").should().not_exist(),
         'this rule\'s target have_decorator("functools.cahce") names nothing: `functools` binds no `cahce`'),
    ]:
        with pytest.raises(ArchRuleError) as failed:
            rule.check()
        (found,) = failed.value.violations
        assert found.message == says and (found.suggestion or "").endswith(UNSUPPRESSABLE), found


#: What no filter can judge, under a rule of absence: the file, what its one finding says, and the line.
NOT_JUDGED = [
    pytest.param("x = = 1\n", "`app/domain/model.py` cannot be parsed: a syntax error", 1, id="a file that does not parse"),
    pytest.param("def told(kinds):\n    try:\n        work()\n    except kinds:\n        pass\n",
                 "whether `except kinds` catches broadly is not known: what `kinds` holds is not read", 4, id="a handler of what is not read"),
]


@pytest.mark.parametrize(("written", "says", "line"), NOT_JUDGED)
def test_what_cannot_be_judged_is_a_cause_and_no_absence(at: Write, written: str, says: str, line: int) -> None:
    rule = no_broad_handler(at({**CLEAN, MODEL: written}))
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    (found,) = failed.value.violations
    assert found.message.startswith(says) and found.line == line and (found.suggestion or "").endswith(UNSUPPRESSABLE), found
    receipt = rule.violations()
    assert len(receipt) == 1 and receipt.examined == 0 and receipt.evidence["undecided"] == 1
    assert "declaredEmpty" not in receipt.evidence, receipt.evidence


def test_an_absence_asked_beside_another_condition_is_none(at: Write) -> None:
    """A rule that asks something else of its elements too has none to ask it of: the kernel's finding of a rule that examined nothing."""
    rule = except_handlers(at({**CLEAN, MODEL: NARROW})).that().reside_in("app/domain/**").catch_broadly().should().not_exist()
    with pytest.raises(ArchRuleError) as failed:
        rule.and_should().not_be_silent().check()
    assert "so this rule checked nothing" in failed.value.violations[0].message


def test_a_green_absence_says_what_it_looked_through(at: Write) -> None:
    """None of how many, in the report a program reads and to a person."""
    at({**CLEAN, MODEL: NARROW})
    pathlib.Path("arch_rules.py").write_text(textwrap.dedent('''
        from eess_py import except_handlers, project
        RULES = [except_handlers(project("app")).that().reside_in("domain/**").catch_broadly().should().not_exist().rule(id="domain/no-broad-handler")]
    '''), encoding="utf-8")
    ran = subprocess.run([sys.executable, "-m", "eess", "check", "--format", "json", "arch_rules.py"], capture_output=True, text=True)
    assert ran.returncode == 0, ran.stdout + ran.stderr
    document = json.loads(ran.stdout)
    assert document["rules"] == [{"rule": "except handlers that reside in 'domain/**' and catch broadly should not exist",
                                  "ruleId": "domain/no-broad-handler", "examined": 0, "of": 2, "unit": "except handlers"}]
    assert any(note["text"].startswith("`domain/no-broad-handler` looked at none of 2 except handlers in the ") for note in document["notes"]), document["notes"]
    assert document["summary"]["total"] == 0 and document["violations"] == []
