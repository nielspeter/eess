"""Python's own module of the name, as much of it as says what its classes extend."""

from collections import namedtuple

_SplitResultBase = namedtuple("_SplitResultBase", "scheme netloc path query fragment")


class SplitResult(_SplitResultBase):
    __slots__ = ()
