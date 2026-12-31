"""Classes under a builtin's name that a `*` import may bind."""

from shop.shadows import *


class OfStarred(Exception):
    pass


class Under(OfStarred):
    pass
