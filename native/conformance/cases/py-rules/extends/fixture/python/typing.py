"""Python's own module of the name, as much of it as says what its classes extend."""

from _typing import Generic, TypeVar


def NamedTuple(typename, fields, /):
    return typename, fields


def TypedDict(typename, fields, /):
    return typename, fields


NamedTuple.__mro_entries__ = lambda bases: (tuple,)
TypedDict.__mro_entries__ = lambda bases: (dict,)
