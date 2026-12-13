# A relative import from a package's `__init__`: its package is itself.
from . import sibling
from .sibling import name
