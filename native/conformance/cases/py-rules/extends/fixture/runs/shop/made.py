"""Two classes, each with a base that a call gives."""

from shop.models import Model


def made():
    return Model


class OfCall(made()):
    pass


class OfAnother(made()):
    pass
