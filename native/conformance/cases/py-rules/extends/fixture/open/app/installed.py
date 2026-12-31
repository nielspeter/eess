"""Bases of packages that are installed."""

import grown.operators
from vendor import Thing
from vendor.models import Handed


class OfVendor(Thing):
    pass


class OfHanded(Handed):
    pass


class OfGrown(grown.operators.Operator):
    """Of a package that extends its own `__path__`."""
