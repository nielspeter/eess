from __future__ import annotations


def run():
    class Address:
        state: list[lambda x: x.upper()]
        names: list[[n for n in "ab"]]

    return Address


def more():
    class Shapes:
        g: list[(x for x in "ab")]
        s: list[{y for y in "ab"}]
        d: list[{k: k for k in "ab"}]

    return Shapes
