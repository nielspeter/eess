import typing

NamedTuple = typing.NamedTuple


def TypedDict(typename, fields, /):
    return typename, fields


TypedDict.__mro_entries__ = lambda bases: (dict,)
