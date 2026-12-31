"""What the builder's types hold (plan 0686, task 60), read by mypy `--strict` from the installed package, as an
adopter's is: each step of a right chain gives the type it should, and each wrong chain is refused with its own error,
the whole message compared, so that one refused for another reason proves nothing. Where no type checker is used, a wrong
chain fails when it is run."""

from __future__ import annotations

import inspect
import os
import pathlib
import re
import subprocess
import sys
from collections.abc import Callable
from typing import Any, get_overloads

import pytest

import eess_py
from eess import _builder as kernel
from eess import internal
from eess_py import ArchConfigError, Project, Refused, RootsNotRead, _builder, calls, files, modules, pattern, project, rules_of, rules_test, stdlib
from eess_py._runtime import Terminals

TYPED = pathlib.Path(__file__).resolve().parent / "fixtures" / "typed"
WRONG = (TYPED / "wrong_chains.py").read_text(encoding="utf-8").splitlines()
#: Each wrong chain: its line, its text and the error it must be given.
CHAINS = [(n, chain, error) for n, line in enumerate(WRONG, 1) for chain, sep, error in [line.partition("  # E: ")] if sep]


@pytest.fixture(scope="module")
def errors() -> list[tuple[str, str]]:
    """What mypy `--strict` says of the two files, each error as `<file>:<line>: <message>`; no configuration read."""
    ran = subprocess.run(
        [sys.executable, "-m", "mypy", "--strict", "--config-file=", "--no-incremental", "--no-error-summary",
         # What follows an `assert` of a rule is code mypy does not read, and says so only with this.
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
    assert len(CHAINS) == 61


def test_no_step_takes_or_gives_a_value_of_any_type() -> None:
    # `Any` would let every mistake after it through, and the wrong chains above are not one of each step and subject.
    offered = [f for module in (_builder, kernel) for f in vars(module).values() if getattr(f, "__module__", "") == module.__name__]
    owners = [c for c in [*offered, Terminals, internal.Terminals] if inspect.isclass(c)]
    public: list[Any] = [f for f in [*offered, *(m for c in owners for m in vars(c).values())]
              if inspect.isfunction(f) and not f.__name__.startswith("_")]
    typed = {f"{f.__qualname__}({name})": str(kind) for f in [*public, Project.__init__, rules_of, rules_test]
             for each in [f, *get_overloads(f)] for name, kind in each.__annotations__.items()}
    assert {name for name, kind in typed.items() if "Any" in kind or "object" in kind} == {
        # The plan and the request are JSON objects.
        "Terminals.plan(return)", "Terminals.request(return)", "Terminals.request(environment)"}
    assert len(public) > 100
    # An option left out has the default that says so: `None` would be one that was lost, read as one left out.
    defaults = [(f"{f.__qualname__}({each.name})", each.default) for f in [*public, Project.__init__, pattern]
                for each in inspect.signature(f).parameters.values() if each.default is not inspect.Parameter.empty]
    assert {name for name, default in defaults if default is not internal.UNSET} == {"Terminals.request(environment)"} and len(defaults) >= 20


@pytest.mark.parametrize(("chain", "expected"), [
    (chain, error) for _, chain, error in CHAINS
    # What stands inside a function is run when the rule is judged (`test_by_hand.py`), and `silent()` with no reason runs.
    if "lambda" not in chain and not chain.startswith((" ", "silent("))
    and (error.endswith(("[attr-defined]", "[call-arg]", "[call-overload]")) or 'expected "list[str]' in error or 'type "None"' in error)])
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
    p, two = project(str(tmp_path / "one")), str(tmp_path / "two")
    modules(p).should().not_import(stdlib()).check()
    wrong: list[tuple[Callable[[], object], type[Exception], str]] = [
        (lambda: modules(p).should().not_import("psycopg").check(),  # type: ignore[arg-type]
         Refused, r'not_import\(\) takes modules_named\("psycopg"\), not "psycopg"'),
        (lambda: modules(project(two, runs="member")).should().not_import(files("m/**")).check(),  # type: ignore[arg-type]
         RootsNotRead, "`runs` is 'member', which is neither"),
        (lambda: modules(p).that().reside_in(["app/**"]).should().not_import(stdlib()).check(),  # type: ignore[arg-type]
         Refused, r"reside_in\(\) takes one glob, a text"),
        (lambda: modules(p).should().not_import(stdlib).check(),  # type: ignore[arg-type]
         TypeError, "function is no value a plan writes$"),
        (lambda: calls(p).that().call(os.getenv).should().expect_non_empty().check(),  # type: ignore[arg-type]
         TypeError, "function is no value a plan writes: a rule names a function or a class by its dotted name, a text"),
        (lambda: calls(p).should().not_call("os.getenv()").check(),
         Refused, r'not_call\(\) takes dotted names .*; "os.getenv\(\)" is a call: write "os.getenv", without the `\(\)`'),
        (lambda: calls(p).that().call("os.getenv").call("os.putenv").should().expect_empty().check(),
         Refused, r'no call is of two functions.* `call\("os.getenv", "os.putenv"\)`'),
        (lambda: calls(p).that().call("os.getenv").and_().call("os.putenv").should().expect_non_empty().check(),
         Refused, r'no call is of two functions.* `call\("os.getenv", "os.putenv"\)`'),
        (lambda: modules(project).should().not_import(stdlib()).check(),  # type: ignore[arg-type]
         AttributeError, "'function' object has no attribute"),
        (lambda: modules(p).should().be_free_of_cycles(ignoring="deferred_imports").check(),  # type: ignore[arg-type]
         Refused, "`ignoring` is \"deferred_imports\", not one of 'deferred-imports'"),
        (lambda: modules(p).should().not_import(stdlib()).check(format="xml"),  # type: ignore[arg-type]
         Refused, 'a `format` that is not .*: "xml"'),
        (lambda: rules_of([modules(p)]),  # type: ignore[type-var]
         ArchConfigError, r"RULES\[0\] is not a rule \(got Modules\)"),
    ]
    for judge, raised, says in wrong:
        with pytest.raises(raised, match=says):
            judge()


def test_one_text_where_a_list_is_meant_is_refused_with_the_form_to_write() -> None:
    # A text is a sequence too: each of its letters was a glob, or a folder.
    with pytest.raises(TypeError, match=re.escape('`ignore` takes a list of texts, and was given one text: write `ignore=["*.gen.py"]`')):
        Project(".", ignore="*.gen.py")  # type: ignore[arg-type]
    with pytest.raises(TypeError, match=re.escape('write `script_dirs=["scripts"]`')):
        project(".", script_dirs="scripts")  # type: ignore[arg-type]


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
    # The ordinary question of a rule that may be absent is asked another way, which the words name.
    rule = modules(project(".")).should().not_import(stdlib())
    with pytest.raises(TypeError, match="to ask whether there is a rule, write `rule is not None`"):
        bool(rule)
