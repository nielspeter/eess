from os import getenv


def read(name: str) -> str:
    return getenv(name)
