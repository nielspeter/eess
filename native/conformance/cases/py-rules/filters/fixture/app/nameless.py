from functools import cache

decorators = [cache]


@decorators[0]
def one(a): ...


@decorators[0]
@cache
def two(a): ...


def three(a): ...
