"""Classes under what Python has compiled, by whatever name a module of its own, a package's or the project's gives it."""

import datetime
import socket
import sqlite3
import struct
import typing

import typing_extensions

from app.faults import Fault

T = typing.TypeVar("T")


class Missing(KeyError):
    pass


class Handed(Fault):
    pass


class Failed(IOError):
    pass


class Slow(socket.timeout):
    pass


class Broken(struct.error):
    pass


class Cut(struct.Cut):
    pass


class Frail(struct.Frail):
    pass


class Port(typing.Generic[T]):
    pass


class Point(typing.NamedTuple):
    x: int


class Options(typing.TypedDict):
    name: str


class Choices(typing_extensions.TypedDict):
    name: str


class Below(Options):
    pass


class Day(datetime.datetime):
    pass


class Stale(sqlite3.Aged):
    pass


class Old(DeprecationWarning):
    pass
