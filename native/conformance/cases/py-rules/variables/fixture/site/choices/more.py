from enum import Enum

from absent_enums import Kind


class Model:
    """No enumeration, though what is under it binds plain values."""


class Kinds(Kind):
    """Of a package that is not installed: nothing says what it is."""


Made = made()

if Made:

    class Either(Enum):
        """One where this branch runs."""

else:

    class Either:
        """And none where this one does."""
