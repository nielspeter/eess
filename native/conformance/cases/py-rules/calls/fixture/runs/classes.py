from os import getenv

from scoped import other


class Binds:
    getenv = other
    here = getenv("A")


class Reads:
    here = getenv("A")


def main() -> None:
    Binds(), Reads()
