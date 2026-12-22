"""What the builder's types hold (plan 0686, task 60), read by mypy `--strict` from the installed package, as an
adopter's is: each step of a right chain gives the type it should, and each wrong chain is refused with its own error,
the whole message compared, so that one refused for another reason proves nothing. Where no type checker is used, a wrong
chain fails when it is run."""

from __future__ import annotations

import pathlib
import re
import subprocess
import sys

import pytest

import eess_py
from eess_py import ArchRuleError, Refused, RootsNotRead, files, modules, project, stdlib

TYPED = pathlib.Path(__file__).resolve().parent / "fixtures" / "typed"
WRONG = (TYPED / "wrong_chains.py").read_text(encoding="utf-8").splitlines()
#: Each wrong chain: its line, its text and the error it must be given.
CHAINS = [(n, chain, error) for n, line in enumerate(WRONG, 1) for chain, sep, error in [line.partition("  # E: ")] if sep]


@pytest.fixture(scope="module")
def errors() -> list[tuple[str, str]]:
    """What mypy `--strict` says of the two files, each error as `<file>:<line>: <message>`; no configuration read."""
    ran = subprocess.run(
        [sys.executable, "-m", "mypy", "--strict", "--config-file=", "--no-incremental", "--no-error-summary",
         "right_chains.py", "wrong_chains.py"],
        cwd=TYPED, capture_output=True, text=True)
    assert ran.returncode == 1 and not ran.stderr, ran.stdout + ran.stderr
    return [(where, message) for where, message in re.findall(r"^(\S+:\d+): error: (.*)$", ran.stdout, re.M)]


def test_each_step_of_a_right_chain_gives_the_type_it_should(errors: list[tuple[str, str]]) -> None:
    assert [e for e in errors if e[0].startswith("right_chains.py")] == []
    # Read, and not skipped: the file holds the chains, and mypy tells a wrong `assert_type` (the last line of the other).
    assert (TYPED / "right_chains.py").read_text(encoding="utf-8").count("\nassert_type(") > 60


def test_each_wrong_chain_is_refused_for_its_own_reason_and_nothing_else_is(errors: list[tuple[str, str]]) -> None:
    said = [(where, message) for where, message in errors if where.startswith("wrong_chains.py")]
    assert said == [(f"wrong_chains.py:{line}", expected) for line, _, expected in CHAINS]
    assert len(CHAINS) == 27


@pytest.mark.parametrize(("chain", "expected"), [(chain, error) for _, chain, error in CHAINS
                                                  if error.endswith(("[attr-defined]", "[call-arg]"))])
def test_a_wrong_chain_fails_where_it_is_run(chain: str, expected: str) -> None:
    raised = AttributeError if expected.endswith("[attr-defined]") else TypeError
    name = re.findall(r'"(\w+)"', expected)[1 if raised is AttributeError else 0]
    # The step the type checker names is the step Python stops at.
    with pytest.raises(raised, match=rf"\b{name}\b"):
        eval(chain, {**vars(eess_py), "p": project(".")})


def test_what_only_a_value_makes_wrong_fails_when_it_is_judged(tmp_path: pathlib.Path) -> None:
    for name, text in {"one/a.py": "X = 1\n", "two/pyproject.toml": '[tool.uv.workspace]\nmembers = ["m", "n"]\n',
                       "two/m/pyproject.toml": '[project]\nname = "m"\nversion = "1"\n',
                       "two/n/pyproject.toml": '[project]\nname = "n"\nversion = "1"\n'}.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    one = str(tmp_path / "one")
    modules(project(one)).should().not_import(stdlib()).check()
    with pytest.raises(Refused, match='"psycopg" is none of files'):
        modules(project(one)).should().not_import("psycopg").check()  # type: ignore[arg-type]
    with pytest.raises(ArchRuleError, match="loaded zero units"):
        modules(project(one, ignore="*.gen.py")).should().not_import(stdlib()).check()  # type: ignore[arg-type]
    with pytest.raises(RootsNotRead, match="names 's', which is no folder"):
        modules(project(one, script_dirs="scripts")).should().not_import(stdlib()).check()  # type: ignore[arg-type]
    with pytest.raises(RootsNotRead, match="`runs` is 'member', which is neither"):
        modules(project(str(tmp_path / "two"), runs="member")).should().not_import(files("m/**")).check()  # type: ignore[arg-type]


def test_a_rule_is_neither_true_nor_false_before_it_is_judged(tmp_path: pathlib.Path) -> None:
    # Any object is true in Python: a test that asserts the rule, and never judges it, passed whatever the rule finds.
    (tmp_path / "a.py").write_text("import os\n", encoding="utf-8")
    (tmp_path / "test_arch.py").write_text(
        "from eess_py import modules, project, stdlib\n\n\ndef test_no_stdlib():\n"
        "    assert modules(project()).that().reside_in('a.py').should().not_import(stdlib())\n", encoding="utf-8")
    ran = subprocess.run([sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "test_arch.py"],
                         cwd=tmp_path, capture_output=True, text=True)
    assert ran.returncode == 1 and "1 failed" in ran.stdout, ran.stdout + ran.stderr
    assert "TypeError: a rule is neither true nor false before it is judged: call its `.check()`" in ran.stdout, ran.stdout
