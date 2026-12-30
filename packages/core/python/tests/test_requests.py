"""Each request says which form of its dialect's answers its host reads (`answers`; ADR-025 clause 3, plan 1203). That every host sends
its number is seen by every suite's own requests (`support/every_request.py`), which is held here to see one that does not."""

from __future__ import annotations

import os
import tomllib
from pathlib import Path

import eess_binding
import pytest

from eess._engine import KERNEL, asked
from eess.internal import Asker

PACKAGES = Path(__file__).resolve().parents[3]


def test_an_asker_writes_the_form_it_reads_into_every_request() -> None:
    md = Asker("eess-md", answers=3)
    assert md.request("judge", kind="rule") == {
        "version": "eess-plan/1", "dialect": "eess-md", "answers": 3, "op": "judge", "cwd": os.getcwd(), "kind": "rule"}
    assert md.request("judge", cwd="/")["cwd"] == "/"


def test_a_folder_that_is_named_is_all_that_is_asked_for(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    gone = tmp_path / "gone"
    gone.mkdir()
    monkeypatch.chdir(gone)
    gone.rmdir()
    assert KERNEL.request("state", cwd="/")["cwd"] == "/"


def test_a_request_that_says_no_form_is_seen_and_is_answered_the_same(every_request_says_its_form: list[str]) -> None:
    with_it = KERNEL.request("call", function="UNSUPPRESSABLE", args=[])
    without = {name: value for name, value in with_it.items() if name != "answers"}
    said = asked(eess_binding.judge, with_it, "a constant")
    assert every_request_says_its_form == []
    assert asked(eess_binding.judge, without, "a constant") == said
    assert every_request_says_its_form == ["eess call: `answers` is None"]
    every_request_says_its_form.clear()


def test_the_suite_of_every_python_package_is_watched() -> None:
    suites = sorted(file for at in ("*/pyproject.toml", "*/python/pyproject.toml") for file in PACKAGES.glob(at))
    assert len(suites) >= 6, suites
    for file in suites:
        options = tomllib.loads(file.read_text(encoding="utf-8"))["tool"]["pytest"]["ini_options"]
        assert ("-p", "every_request") in list(zip(options["addopts"], options["addopts"][1:], strict=False)), file
        folders = [(file.parent / folder).resolve() for folder in options["pythonpath"]]
        assert Path(__file__).resolve().parent / "support" in folders, file
