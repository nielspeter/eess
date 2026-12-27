import enum
from enum import Enum as Enumeration


class Base(str, Enumeration):
    pass


class Worded(Base):
    pass


class Flagged(enum.IntFlag):
    pass


class Plain:
    pass


Renamed = Worded
