"""Classes under what no source says: a module that does not parse, one that is compiled, and one of Python's without its source."""

import decimal

from vendor.quick import Quick
from vendor.spoilt import Spoilt


class OfSpoilt(Spoilt):
    pass


class OfQuick(Quick):
    pass


class Amount(decimal.Decimal):
    pass
