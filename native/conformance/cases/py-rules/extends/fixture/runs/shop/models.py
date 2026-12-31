"""What the shop's classes extend, by each way that a class statement writes a base."""

import abc
from typing import Generic, TypeVar

T = TypeVar("T")


class Base:
    pass


class Model(Base):
    pass


class Audited:
    pass


class Order(Model):
    class Meta:
        """Nested in one that extends, it extends nothing."""

    class Line(Model):
        pass


class Invoice(Audited, Order):
    """At any depth, and by the second of two."""


class Repository(Generic[T]):
    pass


class Orders(Repository[Order]):
    """Of a class that is given an argument; the argument is no base."""


Alias = Model


class OfAlias(Alias):
    pass


class Port(abc.ABC):
    pass


class Kind(type):
    pass


class Made(Audited, metaclass=Kind):
    """A metaclass is no base."""


class Again(Audited):
    pass


class Again(Again):
    """Of the one above it, and none of its own."""


class OfAgain(Again):
    pass


def makes():
    class Local(Order):
        """In a function."""

    return Local


Local = makes()
