import typing
import typing as t
from typing import Any
from typing import Any as Whatever

from app.compat import Any as Reexported
from app.compat import Other


def plain(a: Any) -> Any: ...


def dotted(a: typing.Any, b: t.Any, c: typing . Any) -> int: ...


def renamed(a: Whatever, b: Reexported, c: Other) -> int: ...


def in_text(a: "Any", b: 't.Any', c: "not an expression") -> int: ...


def within(a: list[Any], b: Any | None, c: "list[Any]", d: typing.cast(int, t).Any) -> dict[str, Any]: ...


def star(*args: Any, **kwargs: Any) -> None: ...


def bare_star(*args, key: Any, **kwargs) -> None: ...


def both(a, b: Any): ...


class Model:
    def __init__(self, a: int): ...

    def __call__(self, a): ...

    def __private(self, a): ...

    def _protected(self, a): ...

    class _Hidden:
        def method(self, a): ...


def __init__(a: int): ...


def _helper(a): ...


def __(a): ...


def public():
    def nested(a): ...
