"""Enumerations whose base another package gives, in an environment that has none of those."""

import sys

from gone.db import models

if sys.version_info >= (3, 11):
    from enum import StrEnum
else:
    from backports.strenum import StrEnum

try:
    from enum import StrEnum as Tried
except ImportError:
    from strenum import StrEnum as Tried


class Status(models.TextChoices):
    OPEN = "open"


class Priority(models.IntegerChoices):
    LOW = 1


class Level(StrEnum):
    HIGH = "high"


class Kind(Tried):
    PLAIN = "plain"


class Text(models.TextChoices):
    """The project's own, with no member: Python lets an enumeration have a class under it only so."""


class OfText(Text):
    CLOSED = "closed"


class Order(models.Model):
    name = models.TextField()
