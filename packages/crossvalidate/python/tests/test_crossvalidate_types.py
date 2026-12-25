"""What eess-crossvalidate's builder's types hold (plan 0686, task 87), read by mypy `--strict` from the installed package, as an adopter's is:
each step of a right chain gives the type it should, and each wrong chain is refused with its own error, the whole message compared."""

from __future__ import annotations

import pathlib
import re
import subprocess
import sys

import pytest

TYPED = pathlib.Path(__file__).resolve().parent / "fixtures" / "typed"
WRONG = (TYPED / "wrong_chains.py").read_text(encoding="utf-8").splitlines()
#: Each wrong chain: its line, its text and the error it must be given.
CHAINS = [(n, chain, error) for n, line in enumerate(WRONG, 1) for chain, sep, error in [line.partition("  # E: ")] if sep]


@pytest.fixture(scope="module")
def errors() -> list[tuple[str, str]]:
    """What mypy `--strict` says of the two files, each error as `<file>:<line>: <message>`; no configuration read."""
    ran = subprocess.run(
        [sys.executable, "-m", "mypy", "--strict", "--config-file=", "--no-incremental", "--no-error-summary",
         "--warn-unreachable", "right_chains.py", "wrong_chains.py"],
        cwd=TYPED, capture_output=True, text=True)
    assert ran.returncode == 1 and not ran.stderr, ran.stdout + ran.stderr
    return [(where, message) for where, message in re.findall(r"^(\S+:\d+): error: (.*)$", ran.stdout, re.M)]


def test_each_step_of_a_right_chain_gives_the_type_it_should(errors: list[tuple[str, str]]) -> None:
    assert [e for e in errors if e[0].startswith("right_chains.py")] == []
    # Read, and not skipped: the file holds the chains, and mypy tells a wrong `assert_type` (the last line of the other).
    assert (TYPED / "right_chains.py").read_text(encoding="utf-8").count("assert_type(") >= 3


def test_each_wrong_chain_is_refused_for_its_own_reason_and_nothing_else_is(errors: list[tuple[str, str]]) -> None:
    said = [(where, message) for where, message in errors if where.startswith("wrong_chains.py")]
    assert said == [(f"wrong_chains.py:{line}", expected) for line, _, expected in CHAINS] and len(CHAINS) >= 4
