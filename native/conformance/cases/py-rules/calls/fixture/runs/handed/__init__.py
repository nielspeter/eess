"""A package that uses what it takes from its own modules, and that gives one of them another's name."""
from .compat import ge, surroundings
from .named import named


def main() -> None:
    ge("HOME")
    surroundings.get("HOME")
    named.getenv("HOME")
