"""What eess-crossvalidate's builder's types hold (plan 0686, task 87), read by mypy `--strict` from the installed package, as an adopter's is:
each step of a right chain gives the type it should, and each wrong chain is refused with its own error, the whole message compared."""

from __future__ import annotations

import ast
import pathlib
import re
import subprocess
import sys

import pytest

import eess_crossvalidate
import eess_crossvalidate._builder

TYPED = pathlib.Path(__file__).resolve().parent / "fixtures" / "typed"
WRONG = (TYPED / "wrong_chains.py").read_text(encoding="utf-8").splitlines()
#: Each wrong chain: its line, its text and the error it must be given.
CHAINS = [(n, chain, error) for n, line in enumerate(WRONG, 1) for chain, sep, error in [line.partition("  # E: ")] if sep]


@pytest.fixture(scope="module")
def errors() -> list[tuple[str, str]]:
    """What mypy `--strict` says of the two files, each error as `<file>:<line>: <message>`; no configuration read."""
    ran = subprocess.run(
        [sys.executable, "-m", "mypy", "--strict", "--config-file=", "--no-incremental", "--no-error-summary",
         "--warn-unreachable", "right_chains.py", "wrong_chains.py", "star.py"],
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


def test_every_name_is_written_out_so_that_a_star_import_is_typed(errors: list[tuple[str, str]]) -> None:
    # Plan 0686, task 118: `__all__` held a list made as the package is imported, of which mypy read nothing, so each name of the
    # builder was "not defined" after `from eess_crossvalidate import *`.
    assert [e for e in errors if e[0].startswith("star.py")] == []
    written = ast.parse((pathlib.Path(eess_crossvalidate.__file__)).read_text(encoding="utf-8"))
    [names] = [node.value for node in written.body if isinstance(node, ast.Assign) and getattr(node.targets[0], "id", "") == "__all__"]
    assert isinstance(names, ast.List) and all(isinstance(name, ast.Constant) and isinstance(name.value, str) for name in names.elts)
    assert {*eess_crossvalidate._builder.__all__} <= {*eess_crossvalidate.__all__} and len({*eess_crossvalidate.__all__}) == len(eess_crossvalidate.__all__) == len(names.elts)
