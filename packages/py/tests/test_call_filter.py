"""`calls(p).that().call(…)` (plan 0686, task 105): which calls a rule is about, by what they call and not by how the
file writes it. The names are read as `not_call` reads them, so a call that may be of the name is a line eess-py cannot
judge, never one left out."""

from __future__ import annotations

import pathlib
from collections.abc import Callable, Iterable

import pytest

from eess_py import ArchRuleError, ArchWarning, Finding, Refused, calls, project
from eess_py._builder import CallsFilters

Write = Callable[[str], CallsFilters]

HELPERS = "from subprocess import run as launch\n"
#: One name, reached five ways, and then what is not it: another of the module's, and two callees that are no name.
FIVE_WAYS = """\
import subprocess
import subprocess as sp
from subprocess import run
from subprocess import run as go
from app.helpers import launch

subprocess.run(["a"])
sp.run(["a"])
run(["a"])
go(["a"])
launch(["a"])
subprocess.call(["a"])
[run][0](["a"])
launch.__get__(None)()(["a"])
"""
EITHER = """\
import subprocess

if __debug__:
    go = subprocess.run
else:
    go = subprocess.call

go(["a"])
"""


@pytest.fixture
def at(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> Write:
    """Writes `app/uses.py`, and begins a rule about the calls it makes."""

    def write(uses: str) -> CallsFilters:
        (tmp_path / "app").mkdir(exist_ok=True)
        for name, text in {"__init__.py": "", "helpers.py": HELPERS, "uses.py": uses}.items():
            (tmp_path / "app" / name).write_text(text)
        monkeypatch.chdir(tmp_path)
        return calls(project()).that().reside_in("app/uses.py")

    return write


def lines(found: Iterable[Finding]) -> list[int]:
    return [f.line for f in found]


def test_a_call_is_kept_by_what_it_calls_however_it_is_written(at: Write) -> None:
    kept = at(FIVE_WAYS).call("subprocess.run")
    # `not_call` of the same name says each call kept, on its line.
    found = kept.should().not_call("subprocess.run").violations()
    assert (lines(found), found.examined) == ([7, 8, 9, 10, 11], 5), found
    # Of several names, any.
    assert at(FIVE_WAYS).call("subprocess.run", "subprocess.call").should().expect_non_empty().violations().examined == 6


def test_a_call_that_may_be_of_the_name_is_a_line_that_cannot_be_judged(at: Write) -> None:
    with pytest.raises(ArchRuleError, match=r"whether `go\(\)` calls `subprocess.run` is not known: ") as failed:
        at(EITHER).call("subprocess.run").should().expect_empty().check()
    assert lines(failed.value.violations) == [8]
    # No exclusion waives it, for it is no finding of the rule's.
    with pytest.warns(ArchWarning, match="Unused exclusion 'go'"):
        assert lines(at(EITHER).call("subprocess.run").should().not_call("subprocess.run").excluding("go").violations()) == [8]
    # Where the verdict does not turn on it, nothing is said: every way is asked for, or another filter drops the call.
    assert list(at(EITHER).call("subprocess.run", "subprocess.call").should().expect_non_empty().violations()) == []
    elsewhere = at(EITHER).do_not_reside_in("app/uses.py").call("subprocess.run").should().expect_empty().violations()
    assert list(elsewhere) == []


def test_a_name_that_names_nothing_is_a_finding_of_the_filter(at: Write) -> None:
    # A misspelt name keeps no call, and a module is none, so "there is none" would hold for ever.
    with pytest.raises(ArchRuleError, match=r'this rule.s target call\("subprocess.runn"\) names nothing'):
        at(FIVE_WAYS).call("subprocess.runn").should().expect_empty().check()
    with pytest.raises(ArchRuleError, match=r'this rule.s target call\("subprocess"\) names nothing: `subprocess` is a module'):
        at(FIVE_WAYS).call("subprocess").should().expect_empty().check()


def test_a_method_of_an_object_is_a_finding_of_the_filter_too(at: Write) -> None:
    # Bug 0898: the class of an object is not followed, so the filter would keep nothing, and the rule would pass for ever.
    p = at({"app/main.py": "import subprocess\n\nprocess = subprocess.Popen(['a'])\nprocess.wait()\n"})
    with pytest.raises(ArchRuleError, match=r'call\("subprocess.Popen.wait"\) passes over every object: '):
        calls(p).that().call("subprocess.Popen.wait").should().expect_empty().check()


def test_a_call_that_must_be_there_is_red_where_it_is_not(at: Write) -> None:
    must = at(FIVE_WAYS).call("subprocess.run").should().expect_non_empty()
    must.check()
    with pytest.raises(ArchRuleError, match="NonEmpty|non_empty"):
        at("import subprocess\n\nsubprocess.call(['a'])\n").call("subprocess.run").should().expect_non_empty().check()


def test_two_call_filters_are_refused_for_no_call_is_of_both(at: Write) -> None:
    both = "import os\nimport subprocess\n\nsubprocess.run(['a'])\nos.system('a')\n"
    # Each filter keeps less, so the two would keep nothing, and pass over both calls.
    with pytest.raises(Refused, match=r'no call is of two functions.*: name them all in one, `call\("subprocess.run", "os.system"\)`'):
        at(both).call("subprocess.run").and_().call("os.system").should().expect_empty().check()
    with pytest.raises(ArchRuleError, match="expect_empty"):
        at(both).call("subprocess.run", "os.system").should().expect_empty().check()


NEVER = r'this rule.s not_call\("os.system"\) forbids nothing: call\("subprocess.run"\) leaves only calls of other names'


def test_what_is_forbidden_of_other_calls_than_those_kept_is_a_finding(at: Write) -> None:
    both = "import os\nimport subprocess\n\nsubprocess.run(['a'])\nos.system('a')\n"
    with pytest.raises(ArchRuleError, match=NEVER) as failed:
        at(both).call("subprocess.run").should().not_call("os.system").check()
    # It is of the rule and of no line, so nothing waives it; and what it says to do finds the call.
    assert lines(failed.value.violations) == [0]
    with pytest.raises(ArchRuleError, match=NEVER):
        at(both).call("subprocess.run").should().not_call("os.system").excluding("os.system", "").check()
    assert lines(at(both).should().not_call("os.system").violations()) == [5]
    at(both).call("subprocess.run").should().expect_non_empty().check()


def test_what_is_forbidden_of_other_calls_is_not_said_where_a_call_may_be_both(at: Write) -> None:
    # One name is the other by way of the project, whichever is asked for; one of several is kept too; and nothing is kept.
    run = "import subprocess\n\nsubprocess.run(['a'])\n"
    launch = "from app.helpers import launch\n\nlaunch(['a'])\n"
    for kept, forbidden in (("subprocess.run", "app.helpers.launch"), ("app.helpers.launch", "subprocess.run")):
        assert lines(at(launch).call(kept).should().not_call(forbidden).violations()) == [3], (kept, forbidden)
    # Green over a file that calls it by its own name alone, and red as soon as one calls the other: so it is not said.
    assert list(at(run).call("subprocess.run").should().not_call("app.helpers.launch").violations()) == []
    some = at(run).call("subprocess.run", "os.system").should().not_call("os.system").violations()
    assert list(some) == [], some
    none = at("import os\n\nos.system('a')\n").call("subprocess.run").should().not_call("os.system").expect_empty()
    none.check()
    # A name of the project's that may be the other is not known to be none of it.
    either = "import subprocess\n\nif __debug__:\n    go = subprocess.run\nelse:\n    go = subprocess.call\n\nsubprocess.run(['a'])\n"
    assert list(at(either).call("subprocess.run").should().not_call("app.uses.go").violations()) == []
