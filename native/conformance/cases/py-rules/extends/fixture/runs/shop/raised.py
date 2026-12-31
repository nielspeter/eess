"""A name that is one of Python's own classes, or a function of its."""

import sys

if sys.flags.optimize:
    Raised = open
else:
    Raised = KeyError


class OfRaised(Raised):
    pass


class Apart:
    pass
