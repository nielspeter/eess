import enum
from enum import Enum, IntEnum

from app import kinds
from app.kinds import Base, Flagged, Plain, Renamed, Worded


class Color(Enum):
    RED = 1
    GREEN, BLUE = 2, 3


class Level(IntEnum):
    LOW = 1


class Word(str, enum.Enum):
    ONE = "one"


class Mode(Flagged):
    READ = 1


class Own(Base):
    ONE = "one"


class Further(Worded):
    ONE = "one"


class OfAModule(kinds.Worded):
    ONE = "one"


class ByAnotherName(Renamed):
    ONE = "one"


class Here(Enum):
    pass


class ThereToo(Here):
    ONE = 1


class NoEnumeration(Plain):
    ONE = 1


class Holder:
    class Nested(Enum):
        ONE = 1

    field = 1
