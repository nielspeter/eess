import functools
from functools import lru_cache
from functools import lru_cache as kept


def same(function):
    return function


@lru_cache
def one(name: str) -> str:
    return name


@functools.lru_cache
def two(name: str) -> str:
    return name


@functools.lru_cache()
@same
def three(name: str) -> str:
    return name


@same
@kept
def four(name: str) -> str:
    return name


def main() -> None:
    one("A"), two("A"), three("A"), four("A")
