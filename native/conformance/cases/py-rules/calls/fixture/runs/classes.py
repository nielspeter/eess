from os import getenv

from scoped import other


class Binds:
    getenv = other
    here = getenv("A")


class Reads:
    here = getenv("A")


def main() -> None:
    Binds(), Reads()


def fetch(name: str) -> str:
    return name


class Fetches:
    before = fetch("A")

    def fetch(name: str) -> str:
        return name

    here = fetch("A")


class Perhaps:
    if Binds.here:

        def fetch(name: str) -> str:
            return name

    here = fetch("A")
