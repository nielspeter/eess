from enum import Enum


class Holds:
    class Kind(Enum):
        pass


class Kept(Holds.Kind):
    ONE = 1


class Plain(Holds):
    ONE = 1
