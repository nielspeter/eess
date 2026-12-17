import collections
import typing
from collections import namedtuple
from enum import Enum
from typing import NamedTuple, NewType, ParamSpec, TypedDict, TypeVar

__all__ = ["T", "Point"]
__version__ = "1"

T = TypeVar("T")
P = ParamSpec("P")
Ts = typing.TypeVarTuple("Ts")
Alias = typing.TypeAliasType("Alias", int)
UserId = NewType("UserId", int)
Point = namedtuple("Point", "x y")
Other = collections.namedtuple("Other", "x")
Pair = NamedTuple("Pair", [("left", int)])
Row = TypedDict("Row", {"left": int})
Color = Enum("Color", "RED BLUE")

typed: int = 1
bare = 1
declared: str
declared = "a"
later = 1
later: int = 2
first, second = 1, 2
one = two = 1
(inside) = 1
(parted): int = 1
Json = dict[str, int]
made = dict(a=1)
bare = 2
if made:
    branch = 1
else:
    branch = 2
for each in (1, 2):
    within = each
counted = 0
counted += 1
_ = 1


def sets():
    global shared
    shared = 1


sets()


class Binds:
    global taken
    taken = 1
