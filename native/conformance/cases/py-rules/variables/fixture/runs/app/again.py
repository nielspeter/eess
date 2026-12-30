"""Bases that the module binds more than once (plan 1235, decision 5). A class is an enumeration where each class that its base may
be is one; where one is and another is not, its members are asked for a hint, whichever of the two this run has."""
from enum import Enum, IntEnum

from app.kinds import Base

flag = True


class Order(Enum):
    pass


class Order(Order):  # the one above it, and never itself
    ONE = 1


class Base(Base):  # the import
    ONE = "one"


if flag:

    class Both(Enum):
        pass

else:

    class Both(IntEnum):
        pass


class OfBoth(Both):
    ONE = 1


if flag:

    class Either(Enum):
        pass

else:

    class Either:
        pass


class OfEither(Either):
    ASKED = 1


class Between(Either):
    pass


class Below(Between):
    ASKED = 1


class Last(Enum):
    pass


class Certain(Either, Last):  # by its other base
    ONE = 1


if flag:

    class Made(Enum):
        pass

else:

    def Made():
        return Enum


class OfMade(Made):
    ASKED = 1


if flag:

    class Neither:
        pass

else:

    class Neither(str):
        pass


class OfNeither(Neither):
    ASKED = 1


if flag:
    Known = Enum
else:

    class Known:
        pass


class OfKnown(Known):  # an alias is what a name is, whatever defines it too
    ONE = 1


try:
    from enum import Enum as Tried
except ImportError:

    class Tried:
        pass


class OfTried(Tried):  # and so is an import, but for one that may fail
    ASKED = 1
