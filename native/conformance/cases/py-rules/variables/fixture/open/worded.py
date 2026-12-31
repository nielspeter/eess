"""What a rule is taken at its word for, that a class is an enumeration: what is bound to nothing but what a member can be."""

import enum
from enum import auto as given

from choices.more import Either, Kinds, Made, Model
from gone.db import models


class Size(models.IntegerChoices):
    SMALL = 1
    PAIR = 4, models.label("pair")
    BIG = enum.auto()
    HUGE = given()
    ODD = enum.member(3)
    LENT = models.lent()


class Order(models.Model):
    number = models.TextField()
    kind = "paid"


class Held(Model):
    held = "paid"


class OfKinds(Kinds):
    KIND = 1


class OfMade(Made):
    ONCE = 1


class OfEither(Either):
    EITHER = 1
