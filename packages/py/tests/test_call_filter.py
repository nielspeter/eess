"""`calls(p).that().call(…)` (plan 0686, task 105): which calls a rule is about, by what they call and not by how the
file writes it. The names are read as `not_call` reads them, so a call that may be of the name is a line eess-py cannot
judge, never one left out."""

from __future__ import annotations

import pathlib
from collections.abc import Callable, Iterable

import pytest

from eess_py import ArchRuleError, ArchWarning, Finding, calls, project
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
    # A misspelt name keeps no call, so "there is none" would hold for ever.
    with pytest.raises(ArchRuleError, match=r"this rule's target call\('subprocess.runn'\) names nothing"):
        at(FIVE_WAYS).call("subprocess.runn").should().expect_empty().check()
