"""Bases that are values, and bases that are one of two."""

import sys

from shop.models import Audited, Model


def make():
    return type("Given", (Model,), {})


Base = make()


class Mid(Base):
    pass


class Below(Mid):
    pass


class Beside(Mid):
    pass


class Called(make()):
    pass


class Certain(Base, Model):
    """One base is not known, and the other says yes."""


if sys.flags.optimize:

    class Either(Model):
        pass

else:

    class Either(Audited):
        pass


class OfEither(Either):
    pass


class Both(Either, Model):
    pass
