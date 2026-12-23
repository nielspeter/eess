"""`eess check` is `eess`'s own (plan 0686, task 82; the review of its part a, findings 1 and 2): a rule file of any dialect is
judged by it, eess-py neither asked for nor needed, and an engine that gives no verdict fails the run by name."""

from __future__ import annotations

import importlib.metadata
import pathlib
import subprocess
import sys

import pytest

from eess import _cli

#: A dialect no package has, whose engine answers each rule of `SAID` as is said there, in a file that eess-py was never imported for.
RULES = '''
import json, sys
from eess.internal import Dialect, Terminals

class Answers(Dialect):
    engine = property(lambda self: self)
    ends = True
    def __init__(self, said): self.said = said
    def judge(self, request):
        assert not any(name.partition(".")[0] == "eess_py" for name in sys.modules), "the command asked for eess-py"
        return json.dumps({"stdout": json.dumps(self.said), "stderr": "", "exitCode": 0})
    def request(self, plan, writing): return {"op": "rule", "plan": plan}
    def sentence(self, plan, writing): return None

RULES = [Terminals(Answers(said), (("rules", ()), ("rule", ({"id": id},)))) for id, said in SAID.items()]
'''
PASSED = {"judged": True, "writes": [], "threw": None, "result": {"violations": [], "evidence": {"examined": 1}}}


def check(folder: pathlib.Path, said: object, **others: object) -> subprocess.CompletedProcess[str]:
    """`eess check` of a file whose rule `a/rule` is answered with `said`, and which holds `others` after it."""
    (folder / "rules.py").write_text(f"SAID = { {'a/rule': said, **others}!r}\n{RULES}", encoding="utf-8")
    return subprocess.run([sys.executable, "-m", "eess", "check", "--format", "terminal", "rules.py"], cwd=folder, capture_output=True, text=True)


def test_a_rule_of_any_dialect_is_judged_by_it(tmp_path: pathlib.Path) -> None:
    ran = check(tmp_path, PASSED)
    assert ran.returncode == 0 and "✓ eess — 1 rule across 1 file · 0 failing" in ran.stderr, ran.stdout + ran.stderr


@pytest.mark.parametrize("said", [
    pytest.param({"judged": True, "findings": [{"message": "broken"}], "evidence": {"examined": 1}}, id="findings and no verdict"),
    pytest.param({**PASSED, "result": {"violations": []}}, id="no evidence"),
    pytest.param({**PASSED, "result": None}, id="nothing"),
])
def test_an_answer_that_is_no_verdict_fails_the_run(tmp_path: pathlib.Path, said: object) -> None:
    ran = check(tmp_path, said)
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "a/rule" in out and "no-verdict" in out and "Traceback" not in out, out


def test_a_refused_rule_fails_the_run_beside_one_that_holds(tmp_path: pathlib.Path) -> None:
    refused = {"judged": False, "reason": "no such step"}
    for said, others in ((refused, {"b/rule": PASSED}), (PASSED, {"b/rule": refused})):
        ran = check(tmp_path, said, **others)
        out = ran.stdout + ran.stderr
        assert ran.returncode == 1 and "no such step" in out and "✗ eess — 2 rules across 1 file · 1 of 2 rules failing" in out, out


@pytest.mark.parametrize("ended", [{}, {"writes": []}, {"count": None}, {"count": "0"}])
def test_a_run_that_does_not_say_how_many_it_found_fails(monkeypatch: pytest.MonkeyPatch, ended: dict[str, object]) -> None:
    monkeypatch.setattr(_cli, "_ended", lambda *asked: ended)
    assert _cli.main(["check", "rules.py"]) == 1
    monkeypatch.setattr(_cli, "_ended", lambda *asked: {**ended, "count": 0})
    assert _cli.main(["check", "rules.py"]) == 0


def test_what_violations_threw_fails_the_run(tmp_path: pathlib.Path) -> None:
    ran = check(tmp_path, {**PASSED, "result": None, "threw": {"violations": [], "reason": "a configuration finding", "evidence": None}})
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "a configuration finding" in out and "Traceback" not in out, out


@pytest.mark.parametrize("found", ["", "Finding('a/rule', 'e', 'a.py', 3, 'broken')", "Finding.of({'rule': 'a/rule'}), 'broken'"])
def test_a_rule_error_an_author_raised_is_an_error_of_the_rule_file(tmp_path: pathlib.Path, found: str) -> None:
    """One with no finding of the kernel's to say at its own place would leave the run with nothing to say of it."""
    (tmp_path / "rules.py").write_text(f"from eess import ArchRuleError, Finding\nraise ArchRuleError('not today', [{found}])\n", encoding="utf-8")
    ran = subprocess.run([sys.executable, "-m", "eess", "check", "--format", "terminal", "rules.py"], cwd=tmp_path, capture_output=True, text=True)
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "could not be evaluated" in out and "ArchRuleError: not today (at rules.py:2)" in out and "Traceback" not in out, out


def test_the_command_is_eess_s() -> None:
    (script,) = importlib.metadata.entry_points(group="console_scripts", name="eess")
    assert script.value == "eess._cli:main" and script.dist is not None and script.dist.name == "eess"
    ran = subprocess.run([str(pathlib.Path(sys.executable).parent / "eess"), "--version"], capture_output=True, text=True)
    assert ran.returncode == 0 and ran.stdout.startswith(f"eess {importlib.metadata.version('eess')}, eess-binding "), ran.stdout
