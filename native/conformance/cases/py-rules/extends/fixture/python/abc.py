"""Python's own module of the name, as much of it as says what its classes extend."""


class ABCMeta(type):
    pass


class ABC(metaclass=ABCMeta):
    __slots__ = ()
