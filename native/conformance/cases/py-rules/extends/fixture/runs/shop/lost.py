"""Two names that are one of the project's own classes, or one of Python's own classes, or a function of its."""

import sys

if sys.flags.optimize:

    class Lost:
        pass

else:
    Lost = LookupError

if sys.flags.optimize:
    Opened = open
else:
    from shop.models import Order as Opened


class OfLost(Lost):
    pass


class Gone(KeyError):
    pass


class OfOpened(Opened):
    pass
