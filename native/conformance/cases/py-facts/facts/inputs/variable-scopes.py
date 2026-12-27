from enum import Enum
from typing import Generic, NamedTuple, TypeVar

import collections

T = TypeVar("T")
U: TypeVar = TypeVar("U")
Point = collections.namedtuple("Point", "x y")
left = right = collections.namedtuple("Two", "x")
(one) = make()
one = make
pair, other = make(), 1
once: int
once = 1
again = 1
again: int = 2
again = 3
(bare): int = 1
for once in (1, 2):
    pass


class Color(str, Enum):
    RED = "red"


class Box(Generic[T], collections.abc.Sized, metaclass=Meta):
    size: int = 0
    size = 1
    again = 1
    __hidden = 1
    __hidden: int
    global shared
    shared = make()


class Pair(NamedTuple):
    left: int

    class Inner(*bases, Color):
        left = 1


shared: int


def body():
    class Local(Color, make()):
        field = 1
        field: int

    return Local
