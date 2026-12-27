"""A name of another module that is given what such a call returns."""
from held import AT_THE_TOP


def main() -> None:
    AT_THE_TOP.getenv("EESS")
