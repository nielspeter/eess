"""A name that is one of two of the project's own classes."""

import sys

if sys.flags.optimize:
    from shop.models import Audited as Chosen
else:
    from shop.models import Order as Chosen


class OfChosen(Chosen):
    pass
