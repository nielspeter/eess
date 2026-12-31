"""A base that comes from another module, by each way to import it."""

import shop.models
from shop import models
from shop.models import Model as Stored


class Basket(models.Order):
    pass


class Item(Stored):
    pass


class Whole(shop.models.Audited):
    pass


class Model(Stored):
    """The name of the one that it extends, in another module."""


class OfModel(Model):
    pass
