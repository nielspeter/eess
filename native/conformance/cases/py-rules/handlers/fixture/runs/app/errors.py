from builtins import BaseException as Base, Exception as Plain


class AppError(Exception):
    pass


Anything = Plain
NARROW = (ValueError, KeyError)
MIXED = (ValueError, Exception)
TAKEN = NARROW
ALL = [AppError]


class Holder:
    kinds = (ValueError, Exception)


HELD = Holder()
