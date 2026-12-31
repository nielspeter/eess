"""Classes under what a call gives."""

from vendor.models import Model


def make():
    return type("Made", (Model,), {})


Made = make()


class OfMade(Made):
    pass


class Called(make()):
    pass
