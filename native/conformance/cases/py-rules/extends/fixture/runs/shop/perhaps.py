"""Classes under a builtin's name that the module binds only where a condition holds."""

import sys

from shop import models

if sys.flags.optimize:
    from shop.models import Audited as IndexError

    FileNotFoundError = models.Audited

    class KeyError:
        pass


if sys.version_info < (3, 11):
    from exceptiongroup import ExceptionGroup


class OfOwn(KeyError):
    pass


class OfImported(IndexError):
    pass


class OfAlias(FileNotFoundError):
    pass


class OfPythons(ExceptionGroup):
    pass
