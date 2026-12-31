"""Classes under those of an installed package."""

import vendor.tools
from vendor import Thing
from vendor.tools import Deep, Kind, Plain, Port, Shaped


class OfThing(Thing):
    pass


class OfDeep(Deep):
    pass


class Below(OfDeep):
    pass


class OfShaped(vendor.tools.Shaped):
    pass


class OfKind(Kind):
    pass


class OfPort(Port):
    pass


class OfPlain(Plain):
    pass
