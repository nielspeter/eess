"""Classes under Python's own."""

import collections
import collections.abc
import enum
import urllib.parse
from abc import ABC
from collections.abc import MutableMapping


class Number(enum.IntEnum):
    ONE = 1


class Word(enum.StrEnum):
    ONE = "one"


class Closed(ABC):
    pass


class Table(MutableMapping):
    pass


class Sizes(collections.abc.Sized):
    pass


class User(collections.UserDict):
    pass


class Plain(dict):
    pass


class Ordered(collections.OrderedDict):
    """Of a class that Python has compiled."""


class Address(urllib.parse.SplitResult):
    """Of what a call gives in a module of Python's own."""
