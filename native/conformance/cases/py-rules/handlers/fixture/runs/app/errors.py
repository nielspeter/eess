from builtins import BaseException as Base, Exception as Plain


class AppError(Exception):
    pass


Anything = Plain
NARROW = (ValueError, KeyError)
MIXED = (ValueError, Exception)
TAKEN = NARROW
SUMMED = NARROW + (Plain,)
STARRED = (*NARROW, OSError)
ALL = [AppError]
LISTED = [ValueError, Exception]


class Holder:
    kinds = (ValueError, Exception)


HELD = Holder()


def more():
    return (KeyError,)
