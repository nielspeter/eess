"""What eess-md's builder's types hold (plan 0686, task 82), read by mypy `--strict` from the installed package, as an adopter's is:
each step of a right chain gives the type it should, and each wrong chain is refused with its own error, the whole message
compared. Where no type checker is used, a wrong chain is refused as it is run."""

from __future__ import annotations

import ast
import inspect
import json
import pathlib
import re
import subprocess
import sys
from typing import Any, get_args, get_overloads, get_type_hints

import pytest

import eess_md
import eess_md._builder
from eess.internal import UNSET
from eess_md import ArchConfigError, Refused, _builder
from eess_md.rules import adr, ledger

TYPED = pathlib.Path(__file__).resolve().parent / "fixtures" / "typed"
WRONG = (TYPED / "wrong_chains.py").read_text(encoding="utf-8").splitlines()
#: Each wrong chain: its line, its text and the error it must be given.
CHAINS = [(n, chain, error) for n, line in enumerate(WRONG, 1) for chain, sep, error in [line.partition("  # E: ")] if sep]


DESCRIPTIONS = pathlib.Path(__file__).resolve().parents[4] / "native/api"
API, KERNEL = (json.loads((DESCRIPTIONS / f"{name}.json").read_text(encoding="utf-8")) for name in ("eess-md", "kernel"))
CLASSES = {described["name"]: described for described in [*API["classes"], *KERNEL["classes"]]}
SUBJECTS = {f["name"]: f["returns"]["class"]["name"] for f in API["functions"] if f["role"] == "entry"}


def snake(name: str) -> str:
    return re.sub(r"(?=[A-Z])", "_", name).lower()


def steps(builder: str, *kinds: str) -> set[str]:
    """The steps of these kinds that a builder has, its own and those of what it extends, as Python calls them."""
    described = CLASSES[builder]
    own = {snake(m["name"]) for m in described["methods"] if m.get("kind") in kinds}
    return own.union(*(steps(base["name"], *kinds) for base in described.get("extends", [])))


def offered(stage: type) -> set[str]:
    return {name for name in dir(stage) if not name.startswith("_")} - {"plan"}


@pytest.mark.parametrize(("subject", "builder"), SUBJECTS.items())
def test_each_stage_has_the_steps_of_its_kind_and_satisfy_the_builders_element(subject: str, builder: str) -> None:
    # Read from the description itself, not as the generator lays it out: a step in the wrong stage is one no plan shows.
    begun = get_type_hints(getattr(eess_md, snake(subject)))["return"]
    filters, conditions = (get_type_hints(getattr(begun, name))["return"] for name in ("that", "should"))
    ruled = get_type_hints(conditions.satisfy)["return"]
    # `select()` is the kernel's, among the filters of every builder whose elements the engine selects for a correspondence.
    selects = set() if builder == "CodeBlockRuleBuilder" else {"select"}
    assert offered(filters) == steps(builder, "filter", "dual") | {"and_", "should"} | selects
    assert offered(begun) == offered(filters) | {"that"}
    assert offered(conditions) == steps(builder, "condition", "dual") | {"expect_empty", "expect_non_empty"}
    # What is of no kind there is the runtime's.
    assert offered(ruled) == steps(builder, "metadata", "declaration", "exclusion") | {"and_should", "check", "warn", "violations", "id", "request"}
    base = CLASSES[builder]["extends"][0]
    element = getattr(eess_md, base["typeArgs"][0]["element"]["name"])
    for stage in (filters, conditions):
        ((given,),) = (get_args(kind) for name, kind in get_type_hints(stage.satisfy).items() if name != "return")
        assert given is element
    if selects:
        hints = get_type_hints(filters.select)
        assert get_args(hints["identify"])[0] == [element] and get_args(hints["return"]) == (element,)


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
    assert (TYPED / "right_chains.py").read_text(encoding="utf-8").count("\nassert_type(") > 60


def test_each_wrong_chain_is_refused_for_its_own_reason_and_nothing_else_is(errors: list[tuple[str, str]]) -> None:
    said = [(where, message) for where, message in errors if where.startswith("wrong_chains.py")]
    assert said == [(f"wrong_chains.py:{line}", expected) for line, _, expected in CHAINS]


#: What only a type checker sees as it is written: the values are right, one of them is about another element, and a parser is not asked yet.
TYPES_ALONE = ("assert_type(", "docs(c).that().satisfy(sections_with_content())", "parse_code_blocks(",
               # A field that an element's record does not have is an `AttributeError` when the rule is judged, as its function is asked.
               'docs(c).that().satisfy(define_predicate("have a tree"', 'links(c).that().satisfy(define_predicate("are deep"')


@pytest.mark.parametrize("chain", [chain for _, chain, _ in CHAINS if not chain.startswith(TYPES_ALONE)])
def test_a_wrong_chain_is_refused_where_no_type_checker_is_used(chain: str) -> None:
    names: dict[str, Any] = {**vars(eess_md), "adr_enforcement": adr.adr_enforcement, "c": eess_md.corpus_from_text({"a.md": "# A\n"})}
    with pytest.raises((AttributeError, TypeError, ArchConfigError)) as refused:
        eval(chain, names)
    # Refused as it is written, not as it is judged.
    assert not isinstance(refused.value, Refused)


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


def test_every_name_is_written_out_so_that_a_star_import_is_typed(errors: list[tuple[str, str]]) -> None:
    # Plan 0686, task 118: `__all__` held a list made as the package is imported, of which mypy read nothing, so each name of the
    # builder was "not defined" after `from eess_md import *`.
    assert [e for e in errors if e[0].startswith("star.py")] == []
    written = ast.parse((pathlib.Path(eess_md.__file__)).read_text(encoding="utf-8"))
    [names] = [node.value for node in written.body if isinstance(node, ast.Assign) and getattr(node.targets[0], "id", "") == "__all__"]
    assert isinstance(names, ast.List) and all(isinstance(name, ast.Constant) and isinstance(name.value, str) for name in names.elts)
    assert {*eess_md._builder.__all__} <= {*eess_md.__all__} and len({*eess_md.__all__}) == len(eess_md.__all__) == len(names.elts)
