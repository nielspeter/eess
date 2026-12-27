from __future__ import annotations

import functools
import os


@functools.lru_cache(maxsize=None)
def cached(name: str = os.environ["A"]) -> os.environ["A"]:
    held: os.getenv("A") = name
    return held


def main() -> None:
    cached(), cached(os.getenv("A"))
    f"{os.getenv('A')} {os.environ['A']!r}"
