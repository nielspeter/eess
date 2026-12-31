"""Bases that a class's body or a function names (bug 1233): Python reads the name there first, and the module's only where
nothing has bound it by then. A member of an enumeration is asked for no hint."""
from enum import Enum

from app import kinds
from app.kinds import Base, Plain, Renamed

flag = True


class Here(Enum):
    pass


class NoEnumeration:
    pass


class HidesTheModules:
    class Here:
        pass

    class Of(Here):
        ASKED = 1


class HidesAnImport:
    class Base:
        pass

    class Of(Base):
        ASKED = 1


class ItsOwn:
    class NoEnumeration(Enum):
        pass

    class Plain(Enum):
        pass

    class Alone(Enum):
        pass

    class OfTheModules(NoEnumeration):
        ONE = 1

    class OfAnImports(Plain):
        ONE = 1

    class OfNoOther(Alone):
        ONE = 1


class ByAnotherName:
    Here = kinds.Plain
    NoEnumeration = Enum

    class Of(Here):
        ASKED = 1

    class Named(NoEnumeration):
        ONE = 1


class Imported:
    from app.kinds import Plain as Here

    class Of(Here):
        ASKED = 1


class NotYet:
    class Before(Here):
        ONE = 1

    class Here(Here):
        pass

    class After(Here):
        ONE = 1


class NotSeen:
    class Here:
        pass

    class Inner:
        class Of(Here):  # the module's: a class does not see the names of the one around it
            ONE = 1


class Perhaps:
    if flag:

        class NoEnumeration(Enum):
            pass

    class Of(NoEnumeration):
        ONE = 1


def makes():
    class Local(Enum):
        pass

    class Here:
        pass

    class OfItsOwn(Local):
        ONE = 1

    class HidesTheModules(Here):
        ASKED = 1

    class Held:
        class Around(Local):
            ONE = 1

        class Renamed:
            pass

        class HidesAnImport(Renamed):
            ASKED = 1

    return OfItsOwn, HidesTheModules, Held


Local, Hides, Held = makes()
