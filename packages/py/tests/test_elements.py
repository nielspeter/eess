"""The records an author's function is handed (plan 0686, task 108), generated from eess-py's description: what the engine
sends is read whole, and a field it did not send is never taken for "none"."""

from __future__ import annotations

import dataclasses
import json
import pathlib
from typing import Any, assert_type

import pytest

from eess_py._elements import Argument, Call, Function, Parameter

REPO = pathlib.Path(__file__).resolve().parents[3]
SENT = {e["name"]: e for e in json.loads((REPO / "native/crates/eess-py-native/steps.json").read_text(encoding="utf-8"))["elements"]}

Record = type[Function] | type[Parameter] | type[Call] | type[Argument]
RECORDS: dict[str, Record] = {"Function": Function, "Parameter": Parameter, "Call": Call, "Argument": Argument}


def sent(name: str) -> dict[str, Any]:
    """A record as the engine's table says it sends one, its optional fields `null`."""
    return {field["name"]: None if field.get("optional") else value(field["type"]) for field in SENT[name]["fields"]}


def value(kind: dict[str, Any]) -> Any:
    if "list" in kind:
        return [sent(kind["list"]["element"]["name"])]
    return kind["oneOf"][0] if "oneOf" in kind else {"text": "a", "number": 3, "flag": True}[kind["is"]]


def test_what_the_engine_sends_is_read_whole() -> None:
    function = Function._of(sent("Function"))
    (parameter,) = function.params
    assert parameter == Parameter(name="a", kind="positional-only", annotation=None, has_default=True)
    assert function == Function(
        name="a", qualname="a", is_async=True, in_class=True, params=(parameter,), returns=None, file="a", path="a", line=3)
    assert_type(function.params[0].annotation, str | None)
    call = Call._of(sent("Call"))
    assert call == Call(arguments=(Argument(name=None, kind="positional", value="a"),), file="a", path="a", line=3)
    assert_type(call.arguments[0].name, str | None)


@pytest.mark.parametrize("name", list(SENT))
def test_a_field_that_was_not_sent_is_an_error_and_not_none(name: str) -> None:
    record = RECORDS[name]
    for field in SENT[name]["fields"]:
        lacking = {k: v for k, v in sent(name).items() if k != field["name"]}
        with pytest.raises(KeyError, match=field["name"]):
            record._of(lacking)


def test_a_record_does_not_change_under_the_function_that_reads_it() -> None:
    function = Function._of(sent("Function"))
    with pytest.raises(dataclasses.FrozenInstanceError):
        function.name = "b"  # type: ignore[misc]
    assert {function} == {Function._of(sent("Function"))}
