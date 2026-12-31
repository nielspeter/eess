"""Classes under a name that two calls give, the second of them a class under the first, and one under what no name says."""

from shop.stamped import make

Base = make("Base")


class First(Base):
    pass


Base = make("Base", First)


class Under(Base):
    pass


class Made(make("Made")):
    pass


class OfMade(Made):
    pass
