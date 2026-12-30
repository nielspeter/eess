"""Every request eess's Python code sends while a test runs says which form of the answers its host reads (`answers`; ADR-025
clause 3, plan 1203). A plugin of pytest's that each Python package names in its `pyproject.toml`, so that its whole suite is the check:
a request sent without the number fails the test that sent it, whichever dialect, operation and door it went by. What a test hands the
library itself, by hand, is the test's own, and what a process the test starts sends is not seen."""

from __future__ import annotations

import functools
import json
import sys
from collections.abc import Callable, Iterator
from typing import Any

import eess_binding
import pytest

#: The requests that said no form, each as its dialect and operation, until a test has failed for them.
_SAYING_NONE: list[str] = []


def _watched(own: Callable[..., Any], at: int) -> Callable[..., Any]:
    """`own`, one of the library's ways to be asked, its answer unchanged; the request is its argument at `at`."""

    @functools.wraps(own)
    def asked(*args: Any, **kwargs: Any) -> Any:
        if str(sys._getframe(1).f_globals.get("__name__", "")).split(".")[0].startswith("eess"):
            request = json.loads(args[at])
            answers = request.get("answers")
            if type(answers) is not int or answers < 1:
                _SAYING_NONE.append(f"{request.get('dialect')} {request.get('op')}: `answers` is {answers!r}")
        return own(*args, **kwargs)

    return asked


def _watch() -> None:
    ways = [name for name in vars(eess_binding.Engine) if name.startswith("judge")]
    assert "judge" in ways and "judge_with" in ways, f"the library's handle is asked by {ways}, which this watches"
    for name in ways:
        setattr(eess_binding.Engine, name, _watched(getattr(eess_binding.Engine, name), 1))
    eess_binding.judge = _watched(eess_binding.judge, 0)


_watch()


def _none_said_none() -> None:
    caught = sorted(set(_SAYING_NONE))
    _SAYING_NONE.clear()
    assert not caught, f"sent without the form of the answers the host reads: {caught}"


@pytest.fixture(autouse=True, scope="session")
def every_request_of_the_run_says_its_form() -> Iterator[None]:
    """Set up before every other fixture and torn down after them: what a wider one sends as it ends is seen here."""
    yield
    _none_said_none()


@pytest.fixture(autouse=True)
def every_request_says_its_form() -> Iterator[list[str]]:
    """What was caught, which the test that holds the net itself reads and empties. What was sent before the test began, by a module as
    it is imported or by a fixture of a wider scope, fails the first test after it."""
    yield _SAYING_NONE
    _none_said_none()
