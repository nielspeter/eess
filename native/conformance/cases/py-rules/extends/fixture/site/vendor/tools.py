"""What an installed package makes of its own classes, and of Python's."""

import enum
from abc import ABC

from vendor.models import Model
from vendor.shapes import *


class Kind(enum.Enum):
    pass


class Port(ABC):
    pass


class Deep(Model):
    pass


class Shaped(Shape):
    pass


class Plain:
    pass
