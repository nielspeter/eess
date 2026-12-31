"""Classes whose chain breaks in an installed package."""

from vendor.needs import OfOuter


class Needs(OfOuter):
    pass


class NeedsToo(Needs):
    pass
