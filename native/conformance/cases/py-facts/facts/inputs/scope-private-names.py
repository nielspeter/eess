# In a class, and in the scopes in it, a private name `__x` is `_C__x` (spike 0693).
import os as __os


class Store:
    __slots = 1

    def __get(self, __key):
        return __os.getenv(__key), self.__slots

    def __repr__(self):
        return "x"


class _Hidden:
    def __init__(self, __value):
        self.__value = __value
        import json as __json

        return __json.dumps(__value)


class __Only:
    __x = 1


class Pair[__T]:
    def first(self, __item: __T) -> __T:
        return __item


__Base = list


class Pairs[__U](__Base[__U]):
    pass


class __:
    __x = 1
    y = __x


class Outer:
    __Base = object

    class Inner(__Base):
        pass


class Counter:
    def m(self):
        global __counter
        __counter = 1
        return __counter
