import typing as t
from typing import Any


def raw(a: r"Any") -> int: ...


def joined(a: "A" "ny") -> int: ...


def long(a: """Any""") -> int: ...


def escaped(a: "\x41ny") -> int: ...


def noted(
    a: (
        t  # the module
        .Any
    ),
) -> int: ...


def whole(a: "t.Any") -> int: ...


def within(a: "list[Any]", b: "'Any'") -> int: ...
