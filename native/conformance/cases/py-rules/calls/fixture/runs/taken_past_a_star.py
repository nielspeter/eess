"""What is taken of a call that imports by name, where a `*` import that is not read through may bind the function's name."""
from os import *

HELD = __import__("os")


def main() -> None:
    __import__("os").getenv("EESS")
    HELD.getenv("EESS")
    __import__("os").environ
