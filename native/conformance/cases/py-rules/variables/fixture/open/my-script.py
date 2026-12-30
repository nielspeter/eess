from enum import Enum


class Here(Enum):
    pass


class There(Here):
    ONE = 1


class Plain:
    ONE = 1


def makes():
    class Local(Enum):
        pass

    class Of(Local):
        ONE = 1

    return Of
