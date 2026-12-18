from __future__ import annotations

from json import *
from typing import TYPE_CHECKING

from helpers import X
from support import db

import importlib

if TYPE_CHECKING:
    import nowhere_typed
try:
    import nowhere_tried
except ImportError:
    pass


def load(name):
    import nowhere_later
    return importlib.import_module(name)


ONE = X
