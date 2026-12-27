"""The environment the reader reads is the one a rule's request needs (plan 0686, task 49): a rule
written by hand as its plan, with the environment of the interpreter running these tests, judged by
the installed `eess-binding`. The engine refuses a rule's environment without `builtin_names` or
`named_stdlib_modules`; with them, a forbidden call is found and a misspelt name is a finding, not a
pass."""

from __future__ import annotations

import json
import pathlib
from typing import Any

import eess_binding
import pytest

from eess_py import _environment

FIXTURE = pathlib.Path(__file__).resolve().parent / "fixtures" / "calls"


def plan(name: str) -> dict[str, Any]:
    """`calls(project(root=".")).should().notCall(name)`, as eess-py's builder will write it."""
    return {
        "chain": [
            {"name": "calls", "args": [{"chain": [{"name": "project", "args": [{"root": "."}]}]}]},
            {"name": "should", "args": []},
            {"name": "notCall", "args": [name]},
            {"name": "rule", "args": [{"id": "preview/no-getenv"}]},
        ]
    }


def said(rule: dict[str, Any], environment: object) -> dict[str, Any]:
    request = {
        "version": "eess-plan/1",
        "dialect": "eess-py",
        "op": "rule",
        "cwd": str(FIXTURE),
        "plan": rule,
        "environment": environment,
        "roots": [{"path": ".", "reason": "given"}],
    }
    return eess_binding.parse(eess_binding.judge(json.dumps(request)))


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


def findings(answer: dict[str, Any]) -> list[dict[str, Any]]:
    assert "stdout" in answer, answer
    receipt = json.loads(answer["stdout"])
    assert receipt["judged"] is True and receipt["examined"] == 1, receipt
    found: list[dict[str, Any]] = receipt["findings"]
    return found


def test_a_forbidden_call_is_found_with_the_environment_read() -> None:
    rule = plan("os.getenv")
    found = findings(said(rule, _environment.for_rule(rule)))
    assert [(f["file"], f["line"], f["element"]) for f in found] == [(str(FIXTURE / "app.py"), 5, "os.getenv")], found


def test_a_misspelt_name_is_a_finding_not_a_pass() -> None:
    rule = plan("os.getenvv")
    found = findings(said(rule, _environment.for_rule(rule)))
    # A request that names no host is one of TypeScript's, whose builder writes the plan's own names (task 43).
    assert [f["message"] for f in found] == [
        "this rule's target notCall('os.getenvv') names nothing: `os` binds no `getenvv`"
    ], found


def test_a_rules_environment_without_the_names_is_turned_away() -> None:
    rule = plan("os.getenv")
    environment: dict[str, object] = dict(_environment.for_rule(rule))
    del environment["named_stdlib_modules"]
    answer = said(rule, environment)
    assert "stdout" not in answer and "named_stdlib_modules" in json.dumps(answer), answer
