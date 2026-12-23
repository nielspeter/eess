"""What eess-md's builder's types hold (plan 0686, task 82), read by mypy `--strict` from the installed package, as an adopter's is:
each step of a right chain gives the type it should, and each wrong chain is refused with its own error, the whole message
compared. Where no type checker is used, a wrong chain is refused as it is run."""

from __future__ import annotations

import inspect
import pathlib
import re
import subprocess
import sys
from typing import Any, get_overloads

import pytest

import eess_md
from eess.internal import UNSET
from eess_md import ArchConfigError, _builder
from eess_md.rules import adr, ledger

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
    assert (TYPED / "right_chains.py").read_text(encoding="utf-8").count("\nassert_type(") > 60


def test_each_wrong_chain_is_refused_for_its_own_reason_and_nothing_else_is(errors: list[tuple[str, str]]) -> None:
    said = [(where, message) for where, message in errors if where.startswith("wrong_chains.py")]
    assert said == [(f"wrong_chains.py:{line}", expected) for line, _, expected in CHAINS]


#: What only a type checker sees: the values are right, and one of them is about another element.
TYPES_ALONE = ("assert_type(", "docs(c).that().satisfy(sections_with_content())")


@pytest.mark.parametrize("chain", [chain for _, chain, _ in CHAINS if not chain.startswith(TYPES_ALONE)])
def test_a_wrong_chain_is_refused_where_no_type_checker_is_used(chain: str) -> None:
    names: dict[str, Any] = {**vars(eess_md), "adr_enforcement": adr.adr_enforcement, "c": eess_md.corpus_from_text({"a.md": "# A\n"})}
    with pytest.raises((AttributeError, TypeError, ArchConfigError)) as refused:
        eval(chain, names)
    # Refused as it is written: a rule that came to its terminal would say that it is not judged yet.
    assert getattr(refused.value, "reason", None) != "not-judged-yet"


def test_no_step_takes_or_gives_a_value_of_any_type() -> None:
    # `Any` would let every mistake after it through, and the wrong chains are not one of each step.
    offered = [f for module in (_builder, adr, ledger) for f in vars(module).values() if getattr(f, "__module__", "") == module.__name__]
    public: list[Any] = [f for f in [*offered, *(m for c in offered if inspect.isclass(c) for m in vars(c).values())]
              if inspect.isfunction(f) and not f.__name__.startswith("_")]
    typed = {f"{f.__qualname__}({name})": str(kind) for f in public for each in [f, *get_overloads(f)] for name, kind in each.__annotations__.items()}
    assert {name for name, kind in typed.items() if "Any" in kind} == set()
    # A predicate of any element, which each of these answers.
    assert {name for name, kind in typed.items() if "object" in kind} == {
        "in_documents(return)", "in_sections(return)", "predicate_have_text_matching(return)"}
    assert len(public) > 100
    # An option left out has the default that says so: `None` would be one that was lost, read as one left out.
    defaults = [(f"{f.__qualname__}({each.name})", each.default) for f in public for each in inspect.signature(f).parameters.values()
                if each.default is not inspect.Parameter.empty]
    assert [name for name, default in defaults if default is not UNSET] == [] and len(defaults) > 80
