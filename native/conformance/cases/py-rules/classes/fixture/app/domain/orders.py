"""The domain's classes, in each place a `class` statement may stand."""

from __future__ import annotations

import dataclasses
import typing
from collections import namedtuple


@dataclasses.dataclass(
    frozen=True,
)
@typing.final
class OrderRepository:
    """Decorated: found at its first decorator."""

    table: str = "orders"

    class Meta:
        """Nested in a class."""

        class Deep:
            """Nested in one that is nested."""


class Order:
    class Meta:
        """A second of that name, of another class."""


def make_row() -> type:
    class Row:
        """In a function, and a class in it."""

        class Meta:
            pass

    return Row


async def make_later() -> type:
    class Later:
        pass

    return Later


def published() -> None:
    global Published

    class Published:
        """`global` gives it to the module."""


if typing.TYPE_CHECKING:

    class Reader(typing.Protocol):
        """The first of two of one name in one file."""

else:

    class Reader:
        """The second."""


class Boxrepository[T]:
    """Its name is in small letters but for the first."""


# No `class` statement writes these.
MadeRepository = type("MadeRepository", (), {})
RowRepository = namedtuple("RowRepository", "id")
AliasRepository = OrderRepository
