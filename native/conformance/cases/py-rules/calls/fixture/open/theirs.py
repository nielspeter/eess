class Held:
    from os import getenv


def inner() -> None:
    from os import getenv
    getenv("A")


def getenv(name: str) -> None: ...
