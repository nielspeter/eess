"""What is taken of a call is no name that a `*` import gives: no scope binds it."""
from stars import *


def main() -> None:
    __import__("os").getenv("EESS")
