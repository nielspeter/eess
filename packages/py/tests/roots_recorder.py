"""pytest, run with a plugin that records what pytest puts on `sys.path` while it collects (plan 0686,
task 51): the oracle of the roots' tests.

    python roots_recorder.py <record.json> [pytest's arguments]

run from the folder pytest is to run from. It writes, as JSON, the entries `sys.path` gained from
before pytest started (so its `pythonpath`, which it puts there while it configures, is among them)
to when collection finished, in their order there."""

from __future__ import annotations

import json
import sys

import pytest

BEFORE = list(sys.path)


class Recorder:
    def __init__(self, record: str) -> None:
        self.record = record

    def pytest_collection_finish(self, session: object) -> None:
        gained = [entry for entry in sys.path if entry not in BEFORE]
        with open(self.record, "w", encoding="utf-8") as file:
            json.dump(gained, file)


if __name__ == "__main__":
    sys.exit(pytest.main(sys.argv[2:], plugins=[Recorder(sys.argv[1])]))
