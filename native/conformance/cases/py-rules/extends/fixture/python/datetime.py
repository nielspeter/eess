"""Python's own module of the name, as much of it as says what its classes extend."""

try:
    from _datetime import *
except ImportError:
    from _pydatetime import *

__all__ = ("date", "datetime")
