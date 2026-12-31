"""Bases of the project's that are not found, or not read."""

from app.half import Half
from app.missing import Lost
from app.missing import Lost as Again

from app.core import Command


class OfLost(Lost):
    pass


class OfAgain(Again):
    pass


class OfHalf(Half):
    pass


class OfNothing(Nowhere):
    pass


class OfFunction(Command.make):
    pass
