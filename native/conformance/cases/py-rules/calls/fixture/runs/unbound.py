from os import getenv


class Deleted:
    def getenv(name: str) -> str:
        return name

    own = getenv("A")
    del getenv
    modules = getenv("A")


class DeletedPerhaps:
    def getenv(name: str) -> str:
        return name

    if Deleted.own:
        del getenv
    perhaps = getenv("A")


class Caught:
    def getenv(name: str) -> str:
        return name

    try:
        raise KeyError
    except KeyError as getenv:
        pass
    modules = getenv("A")


class InALoop:
    def getenv(name: str) -> str:
        return name

    for first in (True, False):
        either = getenv("A")
        if first:
            del getenv


class OfAnother:
    def getenv(name: str) -> str:
        return name

    def method(self) -> None:
        getenv = 1
        del getenv

    own = getenv("A")


def main() -> None:
    Deleted(), DeletedPerhaps(), Caught(), InALoop(), OfAnother()
