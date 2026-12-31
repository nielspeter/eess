"""Bases of the standard library's."""

import abc
import typing
from enum import Enum


class Row(typing.NamedTuple):
    id: int


class Closed(abc.ABC):
    pass


class Kind(Enum):
    ONE = 1


class Text(str):
    pass
