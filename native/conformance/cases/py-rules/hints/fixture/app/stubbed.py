# Every function hinted.
from typing import overload


@overload
def pick(a: int) -> int: ...


@overload
def pick(a: str) -> str: ...


def pick(a: int | str) -> int | str:
    return a
