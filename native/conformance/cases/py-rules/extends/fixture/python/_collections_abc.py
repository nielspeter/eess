"""Python's own module of the name, as much of it as says what its classes extend."""

from abc import ABCMeta

__all__ = ["Sized", "Collection", "Mapping", "MutableMapping"]


class Sized(metaclass=ABCMeta):
    pass


class Collection(Sized):
    pass


class Mapping(Collection):
    pass


class MutableMapping(Mapping):
    pass
