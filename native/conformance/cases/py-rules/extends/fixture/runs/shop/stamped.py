"""Classes under what a call gives, one of them under another."""


def make(name, *bases):
    return type(name, bases, {})


Base = make("Base")


class Timestamped(Base):
    pass


class Order(Timestamped):
    pass


class Invoice(Base):
    pass
