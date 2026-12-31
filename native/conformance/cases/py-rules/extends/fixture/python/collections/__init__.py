"""Python's own module of the name, as much of it as says what its classes extend."""

import _collections_abc


class OrderedDict(dict):
    pass


try:
    from _collections import OrderedDict
except ImportError:
    pass


class UserDict(_collections_abc.MutableMapping):
    pass
