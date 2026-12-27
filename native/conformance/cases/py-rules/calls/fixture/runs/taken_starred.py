"""What is taken of a call that imports by name, beside a `*` import of a module that is read and binds no `__import__`."""
from stars import *


def main() -> None:
    __import__("os").getenv("EESS")
