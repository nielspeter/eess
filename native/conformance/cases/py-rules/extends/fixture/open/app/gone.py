"""Bases of packages that are not installed."""

import absent.orm
from elsewhere import Base

from app.core import Model


class Written(absent.orm.Model):
    """By the very name that a rule asks for."""


class Under(Written):
    pass


class OfOther(Base):
    pass


class OfBoth(Base, absent.orm.Model):
    """One base is not known, and the other says yes."""


class OfOwn(Base, Model):
    pass


class OfPython(ValueError):
    pass
