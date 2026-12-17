import os
from os import getenv


def other(name: str) -> str:
    return name


def main() -> None:
    [os.getenv("A") for os in [Fake()]]
    os.getenv("A")
    hides(other)
    local()
    (lambda getenv: getenv("A"))(other)
    Within().read()


def hides(getenv) -> None:
    getenv("A")


def local() -> None:
    getenv = other
    getenv("A")


class Fake:
    def getenv(self, name: str) -> str:
        return name


class Within:
    getenv = other

    def read(self) -> str:
        return getenv("A")
